// The hero art: GaussianExpo's three layers, drawn as the stacked glass slabs of the NYC Tron UI
// mark. Each slab is labelled, so the picture is also the architecture.
const FACE =
  "M-141 -10 -19 -72 Q0 -82 19 -72 L141 -10 Q161 0 141 10 L19 72 Q0 82 -19 72 L-141 10 Q-161 0 -141 -10Z";
const SIDE =
  "M-151 0V13Q-151 19 -141 23L-19 85Q0 95 19 85L141 23Q151 19 151 13V0Z";
// A "G" laid flat on the top face by the same isometric matrix the Tron mark uses for its "T".
const GLYPH =
  "M38 -30Q26 -44 4 -44Q-40 -44 -40 0Q-40 44 4 44Q40 44 40 4V-6H4V14H16Q14 22 4 22Q-16 22 -16 0Q-16 -22 4 -22Q16 -22 22 -14Z";

const layers = [
  {
    y: -84,
    label: "Your React Native app",
    note: "Avatar, AvatarDriver, GaussianView",
    top: true,
  },
  { y: 0, label: "Nitro v1 bindings", note: "HybridObjects over a C ABI" },
  { y: 84, label: "Rust engine", note: "decoders, GNM rig, Metal and Vulkan" },
];

export function StackArt() {
  return (
    <svg
      className="stack-art"
      viewBox="0 0 700 440"
      role="img"
      aria-labelledby="stack-art-title"
    >
      <title id="stack-art-title">
        GaussianExpo is three layers: your React Native app, Nitro v1 bindings,
        and a Rust engine that decodes splats, evaluates the GNM rig and renders
        with Metal or Vulkan.
      </title>
      <defs>
        <linearGradient id="sa-glass" x2=".8" y2="1">
          <stop stopColor="#e9ffff" />
          <stop offset=".45" stopColor="#9ebeff" />
          <stop offset="1" stopColor="#4773ff" />
        </linearGradient>
        <linearGradient id="sa-side">
          <stop stopColor="#2445ea" />
          <stop offset=".45" stopColor="#82edff" />
          <stop offset=".5" stopColor="#d6faff" />
          <stop offset=".56" stopColor="#4076ff" />
          <stop offset="1" stopColor="#1026ad" />
        </linearGradient>
        <linearGradient id="sa-blue" x2=".85" y2=".9">
          <stop stopColor="#75eaff" />
          <stop offset=".5" stopColor="#436fff" />
          <stop offset="1" stopColor="#1727ce" />
        </linearGradient>
        <pattern
          id="sa-grid"
          width="64"
          height="32"
          patternUnits="userSpaceOnUse"
        >
          <path
            d="M0 16 32 0 64 16 32 32Z"
            stroke="#7e9bfa"
            strokeOpacity=".38"
            fill="none"
          />
        </pattern>
        <radialGradient id="sa-fade">
          <stop offset=".4" stopColor="white" />
          <stop offset="1" stopColor="white" stopOpacity="0" />
        </radialGradient>
        <mask id="sa-mask">
          <rect width="700" height="440" fill="url(#sa-fade)" />
        </mask>
        <filter id="sa-blur" x="-50%" y="-80%" width="200%" height="280%">
          <feGaussianBlur stdDeviation="17" />
        </filter>
        <path id="sa-face" d={FACE} />
      </defs>
      <rect
        width="700"
        height="440"
        fill="url(#sa-grid)"
        mask="url(#sa-mask)"
      />
      <g transform="translate(220 215)">
        <ellipse
          cy="112"
          rx="130"
          ry="48"
          fill="#4164ff"
          opacity=".4"
          filter="url(#sa-blur)"
        />
        <path
          d="M-151 -84V96M151 -84V96M0 10V180"
          stroke="#6689ff"
          strokeDasharray="3 4"
        />
        {[...layers].reverse().map((l) => (
          <g key={l.label} transform={`translate(0 ${l.y})`}>
            <path d={SIDE} fill="url(#sa-side)" />
            <use
              href="#sa-face"
              fill={l.top ? "url(#sa-blue)" : "url(#sa-glass)"}
              stroke="#fff"
              strokeWidth="2"
            />
            {l.top ? (
              <>
                <use
                  href="#sa-face"
                  transform="scale(.92)"
                  fill="none"
                  stroke="#d1faff"
                  opacity=".6"
                />
                <path
                  transform="matrix(1 .51 -1 .51 0 0)"
                  d={GLYPH}
                  fill="white"
                />
              </>
            ) : (
              <>
                <use href="#sa-face" fill="url(#sa-grid)" />
                <use
                  href="#sa-face"
                  transform="scale(.8)"
                  fill="#1c38ff"
                  filter="url(#sa-blur)"
                  opacity=".55"
                />
              </>
            )}
          </g>
        ))}
        {layers.map((l) => (
          <g key={`label-${l.label}`} className="stack-label">
            <path
              d={`M158 ${l.y + 6}H196`}
              stroke="#6689ff"
              strokeDasharray="3 4"
            />
            <circle cx="158" cy={l.y + 6} r="3" fill="#234de1" />
            <text x="206" y={l.y + 4}>
              {l.label}
            </text>
            <text x="206" y={l.y + 24} className="note">
              {l.note}
            </text>
          </g>
        ))}
      </g>
    </svg>
  );
}
