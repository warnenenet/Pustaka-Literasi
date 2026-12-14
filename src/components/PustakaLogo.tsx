interface PustakaLogoProps {
  variant?: 'wood' | 'light' | 'badge';
  className?: string;
}

export function PustakaLogo({ variant = 'wood', className = 'w-7 h-7' }: PustakaLogoProps) {
  const isWood = variant === 'wood';
  const bgFill = isWood ? 'rgba(255, 248, 235, 0.16)' : variant === 'badge' ? '#115E59' : '#FFF7ED';
  const borderStroke = isWood ? 'rgba(253, 230, 138, 0.55)' : variant === 'badge' ? '#0F766E' : '#FDBA74';
  const coverStroke = isWood ? '#FDE68A' : variant === 'badge' ? '#CCFBF1' : '#9A3412';
  const pageFill = isWood ? '#FFFDF7' : '#FFFFFF';
  const ribbonFill = isWood ? '#F59E0B' : '#E07A2B';

  return (
    <svg
      viewBox="0 0 36 36"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={className}
      aria-hidden="true"
    >
      <rect x="1.5" y="1.5" width="33" height="33" rx="9" fill={bgFill} stroke={borderStroke} strokeWidth="1.5" />
      {/* Open Book Pages */}
      <path
        d="M8.5 11.2C8.5 10.2 9.3 9.4 10.3 9.4C13.1 9.4 16 10.4 18 12.1C20 10.4 22.9 9.4 25.7 9.4C26.7 9.4 27.5 10.2 27.5 11.2V24.6C27.5 25.5 26.8 26.2 25.9 26.2C23.1 26.2 20.1 26.9 18 28.4C15.9 26.9 12.9 26.2 10.1 26.2C9.2 26.2 8.5 25.5 8.5 24.6V11.2Z"
        fill={pageFill}
        stroke={coverStroke}
        strokeWidth="1.5"
        strokeLinejoin="round"
      />
      {/* Center Spine Fold */}
      <path d="M18 12.1V28.2" stroke={coverStroke} strokeWidth="1.4" strokeLinecap="round" />
      {/* Literary Lines */}
      <path d="M11.3 14.3H15.2M11.3 17.6H15.2M11.3 20.9H14.6" stroke="#94A3B8" strokeWidth="1.3" strokeLinecap="round" />
      <path d="M20.8 17.6H24.7M20.8 20.9H24.7" stroke="#94A3B8" strokeWidth="1.3" strokeLinecap="round" />
      {/* Bookmark / Literacy Ribbon */}
      <path d="M21.4 8.2H24.8V15.4L23.1 13.9L21.4 15.4V8.2Z" fill={ribbonFill} />
    </svg>
  );
}
