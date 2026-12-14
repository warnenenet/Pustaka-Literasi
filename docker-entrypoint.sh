#!/bin/sh
set -eu

PG_USER="${POSTGRES_USER:-pustaka}"
PG_PASS="${POSTGRES_PASSWORD:-pustaka_local_pass}"
PG_DB="${POSTGRES_DB:-pustaka_literasi}"
PGDATA="${PGDATA:-/var/lib/postgresql/data}"
STARTED_LOCAL_PG=0
PG_BIN=""
SERVER_PID=""

cleanup() {
    if [ -n "$SERVER_PID" ] && kill -0 "$SERVER_PID" 2>/dev/null; then
        kill -TERM "$SERVER_PID" 2>/dev/null || true
        wait "$SERVER_PID" 2>/dev/null || true
    fi
    if [ "$STARTED_LOCAL_PG" = "1" ] && [ -n "$PG_BIN" ]; then
        su -s /bin/sh postgres -c "'$PG_BIN/pg_ctl' -D '$PGDATA' -m fast -w stop" >/dev/null 2>&1 || true
    fi
}

trap cleanup INT TERM

if [ -z "${DATABASE_URL:-}" ]; then
    PG_BIN="$(find /usr/lib/postgresql -maxdepth 2 -name bin -type d | sort -V | tail -n 1)"
    if [ -z "$PG_BIN" ] || [ ! -x "$PG_BIN/pg_ctl" ]; then
        echo "Error: Binary PostgreSQL internal tidak ditemukan di /usr/lib/postgresql." >&2
        exit 1
    fi

    mkdir -p /var/lib/postgresql "$PGDATA" /var/run/postgresql
    chown -R postgres:postgres /var/lib/postgresql /var/run/postgresql
    chmod 700 "$PGDATA"

    if [ ! -f "$PGDATA/PG_VERSION" ]; then
        echo "Menginisialisasi klaster PostgreSQL internal di $PGDATA..."
        su -s /bin/sh postgres -c "'$PG_BIN/initdb' -D '$PGDATA' --encoding=UTF8 --locale=C.UTF-8 --auth-local=trust --auth-host=scram-sha-256"
    fi

    echo "Menyalakan PostgreSQL internal..."
    su -s /bin/sh postgres -c "'$PG_BIN/pg_ctl' -D '$PGDATA' -o \"-c listen_addresses='127.0.0.1' -c port=5432 -c unix_socket_directories='/var/run/postgresql'\" -l /var/lib/postgresql/postgres.log -w start"
    STARTED_LOCAL_PG=1

    i=0
    until su -s /bin/sh postgres -c "'$PG_BIN/pg_isready' -h 127.0.0.1 -p 5432" >/dev/null 2>&1; do
        i=$((i + 1))
        if [ "$i" -ge 30 ]; then
            echo "Error: PostgreSQL internal gagal siap dalam 30 detik." >&2
            cat /var/lib/postgresql/postgres.log >&2 || true
            exit 1
        fi
        sleep 1
    done

    su -s /bin/sh postgres -c "'$PG_BIN/psql' -v ON_ERROR_STOP=1 -h /var/run/postgresql -d postgres" <<SQL
DO \$\$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = '$PG_USER') THEN
        CREATE ROLE "$PG_USER" WITH LOGIN PASSWORD '$PG_PASS';
    ELSE
        ALTER ROLE "$PG_USER" WITH LOGIN PASSWORD '$PG_PASS';
    END IF;
END
\$\$;
SQL

    DB_EXISTS="$(su -s /bin/sh postgres -c "'$PG_BIN/psql' -tAc \"SELECT 1 FROM pg_database WHERE datname='$PG_DB'\" -h /var/run/postgresql -d postgres")"
    if [ "$DB_EXISTS" != "1" ]; then
        su -s /bin/sh postgres -c "'$PG_BIN/createdb' -h /var/run/postgresql -O '$PG_USER' '$PG_DB'"
    fi

    su -s /bin/sh postgres -c "'$PG_BIN/psql' -v ON_ERROR_STOP=1 -h /var/run/postgresql -d '$PG_DB'" <<SQL
CREATE EXTENSION IF NOT EXISTS "pgcrypto";
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS unaccent;
GRANT ALL PRIVILEGES ON DATABASE "$PG_DB" TO "$PG_USER";
GRANT ALL ON SCHEMA public TO "$PG_USER";
ALTER DATABASE "$PG_DB" OWNER TO "$PG_USER";
SQL

    export DATABASE_URL="postgres://${PG_USER}:${PG_PASS}@127.0.0.1:5432/${PG_DB}"
    echo "PostgreSQL internal siap. DATABASE_URL disetel otomatis."
fi

if [ "$STARTED_LOCAL_PG" = "1" ]; then
    su -p -s /bin/sh pustaka -c "exec /usr/local/bin/server" &
    SERVER_PID=$!
    wait "$SERVER_PID"
    STATUS=$?
    cleanup
    exit "$STATUS"
else
    exec su -p -s /bin/sh pustaka -c "exec /usr/local/bin/server"
fi
