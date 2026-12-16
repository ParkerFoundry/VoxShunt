interface VoxEmblemProps {
  size?: number;
  active?: boolean;
}

export function VoxEmblem({ size = 30, active = true }: VoxEmblemProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className="shrink-0"
    >
      {/* Outer dark housing */}
      <circle cx="32" cy="32" r="28" fill="#101216" />

      {/* 8-tooth Mechanicus cog ring */}
      <g fill={active ? "#D89B3C" : "#5A5F6A"}>
        {[0, 45, 90, 135, 180, 225, 270, 315].map((deg) => (
          <rect
            key={deg}
            x="28.5"
            y="2.5"
            width="7"
            height="7"
            rx="1"
            transform={`rotate(${deg} 32 32)`}
          />
        ))}
      </g>

      <circle
        cx="32"
        cy="32"
        r="22.5"
        stroke={active ? "#D89B3C" : "#5A5F6A"}
        strokeWidth="3.5"
      />
      <circle
        cx="32"
        cy="32"
        r="17.5"
        stroke="#272B34"
        strokeWidth="1"
        strokeDasharray="3 2"
      />

      {/* Signal shunt waveform */}
      <path
        d="M15 32 H23 L28 19 L36 45 L41 32 H49"
        stroke={active ? "#F2B84B" : "#7A808D"}
        strokeWidth="3.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />

      {/* Crimson core indicator */}
      <circle cx="32" cy="32" r="3" fill={active ? "#C0392B" : "#444954"} />
    </svg>
  );
}
