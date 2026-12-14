import { useEffect, useState, type FormEvent } from 'react';
import { LockKeyhole, ShieldCheck, UserPlus, LogIn } from 'lucide-react';

export interface StaffUser {
  id: string;
  fullName: string;
  email: string;
  role: 'admin' | 'librarian';
}

interface LoginViewProps {
  intendedRoute: '/admin' | '/librarian';
  currentUser: StaffUser | null;
  onAuthSuccess: (token: string, user: StaffUser) => void;
  onCancel: () => void;
}

export function LoginView({
  intendedRoute,
  currentUser,
  onAuthSuccess,
  onCancel,
}: LoginViewProps) {
  const [statusLoading, setStatusLoading] = useState(true);
  const [needsSetup, setNeedsSetup] = useState(false);
  const [envAdminConfigured, setEnvAdminConfigured] = useState(false);

  const [fullName, setFullName] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [role, setRole] = useState<'admin' | 'librarian'>(
    intendedRoute === '/librarian' ? 'librarian' : 'admin',
  );
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    fetch('/api/auth/status')
      .then((r) => r.json())
      .then((data: { needsInitialSetup?: boolean; envAdminConfigured?: boolean }) => {
        if (cancelled) return;
        setNeedsSetup(Boolean(data.needsInitialSetup));
        setEnvAdminConfigured(Boolean(data.envAdminConfigured));
      })
      .catch(() => {
        // Keep login mode fallback
      })
      .finally(() => {
        if (!cancelled) setStatusLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      const endpoint = needsSetup ? '/api/auth/setup' : '/api/auth/login';
      const body = needsSetup
        ? { fullName: fullName.trim(), email: email.trim(), password, role }
        : { email: email.trim(), password, roleHint: role };

      const res = await fetch(endpoint, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      });
      const data = (await res.json().catch(() => ({}))) as {
        token?: string;
        user?: StaffUser;
        error?: string;
      };
      if (!res.ok || !data.token || !data.user) {
        setError(data.error || 'Autentikasi gagal. Periksa kembali kredensial Anda.');
        setSubmitting(false);
        return;
      }
      onAuthSuccess(data.token, data.user);
    } catch {
      setError('Tidak dapat terhubung ke server autentikasi.');
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section
      className="w-full flex-1 min-h-[calc(100dvh-4rem)] flex items-center justify-center px-[clamp(1rem,4vw,3rem)] py-10"
      aria-label="Autentikasi Staf Perpustakaan"
      data-testid="login-view"
    >
      <div className="w-full max-w-md bg-white border border-stone-200 rounded-2xl shadow-lg p-6 sm:p-7 space-y-5">
        <div className="flex items-start gap-3">
          <div className="w-10 h-10 rounded-xl bg-amber-100 text-[#C25E16] flex items-center justify-center shrink-0">
            {needsSetup ? <UserPlus className="w-5 h-5" /> : <LockKeyhole className="w-5 h-5" />}
          </div>
          <div>
            <h1 className="text-base font-bold text-stone-900">
              {needsSetup ? 'Registrasi Akun Pengelola Awal' : 'Masuk Portal Pengelola'}
            </h1>
            <p className="text-xs text-stone-600 mt-0.5">
              {needsSetup
                ? 'Belum ada akun terdaftar. Buat akun pertama untuk membuka panel pengelolaan perpustakaan.'
                : 'Masuk dengan akun Pustakawan atau Admin untuk mengelola katalog, peminjaman, dan anggota.'}
            </p>
          </div>
        </div>

        {currentUser && currentUser.role !== 'admin' && intendedRoute === '/admin' && (
          <div className="rounded-lg bg-amber-50 border border-amber-200 px-3 py-2 text-xs text-amber-900">
            Anda saat ini masuk sebagai <strong>{currentUser.role}</strong>. Halaman{' '}
            <span className="font-mono">/admin</span> memerlukan peran <strong>admin</strong>.
          </div>
        )}

        {statusLoading ? (
          <div className="space-y-3 py-4">
            <div className="h-9 rounded-lg skeleton-shimmer" />
            <div className="h-9 rounded-lg skeleton-shimmer" />
            <div className="h-10 rounded-lg skeleton-shimmer" />
          </div>
        ) : (
          <form onSubmit={handleSubmit} className="space-y-3.5">
            {needsSetup && (
              <div>
                <label htmlFor="staff-name" className="block text-xs font-semibold text-stone-700 mb-1">
                  Nama Lengkap Staf
                </label>
                <input
                  id="staff-name"
                  type="text"
                  required
                  value={fullName}
                  onChange={(e) => setFullName(e.target.value)}
                  placeholder="Contoh: Nadia Pustakawan"
                  className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-[#E07A2B]"
                />
              </div>
            )}

            <div>
              <label htmlFor="staff-email" className="block text-xs font-semibold text-stone-700 mb-1">
                Username atau Email Staf
              </label>
              <input
                id="staff-email"
                type="text"
                required
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                placeholder="admin atau staf@pustaka.ac.id"
                className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-[#E07A2B]"
              />
            </div>

            <div>
              <label htmlFor="staff-password" className="block text-xs font-semibold text-stone-700 mb-1">
                {envAdminConfigured && !needsSetup ? 'Passcode / Kata Sandi Staf' : 'Kata Sandi (min. 6 karakter)'}
              </label>
              <input
                id="staff-password"
                type="password"
                required
                minLength={6}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="••••••••"
                className="w-full px-3 py-2 text-xs border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-[#E07A2B]"
              />
            </div>

            {(needsSetup || envAdminConfigured) && (
              <div>
                <label htmlFor="staff-role" className="block text-xs font-semibold text-stone-700 mb-1">
                  Peran Akses (RBAC)
                </label>
                <select
                  id="staff-role"
                  value={role}
                  onChange={(e) => setRole(e.target.value as 'admin' | 'librarian')}
                  className="w-full px-3 py-2 text-xs bg-white border border-stone-300 rounded-lg focus:outline-none focus-visible:ring-2 focus-visible:ring-[#E07A2B]"
                >
                  <option value="admin">Admin (Panel Admin + Pustakawan)</option>
                  <option value="librarian">Pustakawan (Sirkulasi & Peminjaman)</option>
                </select>
              </div>
            )}

            {error && (
              <p
                role="alert"
                className="text-xs font-medium text-rose-700 bg-rose-50 border border-rose-200 rounded-lg px-3 py-2"
              >
                {error}
              </p>
            )}

            <div className="flex items-center gap-2 pt-1">
              <button
                type="button"
                onClick={onCancel}
                className="px-4 py-2.5 text-xs font-semibold text-stone-700 bg-stone-100 hover:bg-stone-200 rounded-lg cursor-pointer"
              >
                Kembali
              </button>
              <button
                type="submit"
                disabled={submitting}
                className="flex-1 inline-flex items-center justify-center gap-2 px-4 py-2.5 text-xs font-bold text-white bg-stone-900 hover:bg-stone-800 rounded-lg disabled:opacity-50 cursor-pointer"
              >
                <ShieldCheck className="w-4 h-4" />
                <span>
                  {submitting
                    ? 'Memverifikasi...'
                    : needsSetup
                      ? 'Aktifkan Akun & Masuk'
                      : 'Masuk Portal'}
                </span>
              </button>
            </div>
          </form>
        )}

        {!needsSetup && !statusLoading && (
          <div className="pt-3 border-t border-stone-100 flex items-center gap-2 text-[11px] text-stone-500">
            <LogIn className="w-3.5 h-3.5 shrink-0" />
            <span>Token sesi disimpan aman di memori aplikasi dan tidak ditulis ke localStorage.</span>
          </div>
        )}
      </div>
    </section>
  );
}
