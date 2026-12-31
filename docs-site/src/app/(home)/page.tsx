import Link from "next/link";
import { pins } from "@/lib/site-data";
import { gitConfig } from "@/lib/shared";
import { StackArt } from "./stack-art";

const repoUrl = `https://github.com/${gitConfig.user}/${gitConfig.repo}`;

// The three things an app does with GaussianExpo. The code is taken from docs/usage.md and
// docs/spatial-persona.md, which are the pages the links open.
const stages: {
  id: string;
  label: string;
  title: string;
  text: string;
  href: string;
  path: string[];
  file: string;
  code: string[];
}[] = [
  {
    id: "load",
    label: "Load",
    title: "Load a verified Avatar Bundle",
    text: "Avatar.load reads a v1 bundle, checks the manifest, both SHA-256 digests and the splat budget in native code, and binds the cloud to its GNM rig.",
    href: "/docs/avatars/avatar-bundle",
    path: ["Bundle", "Checks", "Rig"],
    file: "load.ts",
    code: [
      "import { Avatar } from 'gaussianexpo'",
      "",
      "const avatar = await Avatar.load(source, { target: 'android-xr' })",
      "// rejects with E_MANIFEST_INVALID, a digest",
      "// mismatch or an over-budget cloud",
    ],
  },
  {
    id: "drive",
    label: "Drive",
    title: "Drive it with one native writer",
    text: "Each frame, pass the driver what you know: tracked face, gaze and hands, the speech track’s clock, the app’s pose. It fills the rest with seeded idle motion and solves on the render thread.",
    href: "/docs/avatars/driving-an-avatar",
    path: ["Tracking", "Speech", "Pose", "Idle"],
    file: "drive.ts",
    code: [
      "const driver = avatar.createDriver({",
      "  speechTrack: { frames: speechBytes, framesPerSecond: 30 },",
      "  idle: { seed: 7 },",
      "})",
      "",
      "driver.update({",
      "  timeSeconds: context.currentTime - start,",
      "  gaze: { left, right },",
      "  hands: { left: hands.left, right: hands.right },",
      "  conversation: 'listening',",
      "})",
    ],
  },
  {
    id: "render",
    label: "Render",
    title: "Render it natively",
    text: "GaussianView draws the scene with Metal on Apple platforms and Vulkan on Android. It is transparent behind the splats and frames the scene from the front without a camera.",
    href: "/docs/getting-started/usage",
    path: ["Scene", "wgpu", "Metal / Vulkan"],
    file: "Persona.tsx",
    code: [
      "import { GaussianView } from 'gaussianexpo'",
      "",
      "<GaussianView",
      "  style={{ flex: 1 }}",
      "  scene={scene}",
      "  onReady={() => console.log('first frame presented')}",
      "  onError={(message) => console.error(message)}",
      "/>",
    ],
  },
];

// From photographs to a talking avatar: a real sequence.
const steps: { title: string; text: string; href: string; link: string }[] = [
  {
    title: "Capture",
    text: "Two native apps and a private Studio process walk you through the photographs a head needs.",
    href: "/docs/capture/guided-capture",
    link: "Guided capture",
  },
  {
    title: "Reconstruct",
    text: "Reconstruct on a private Linux instance you run, one per capture, then refine the skin.",
    href: "/docs/capture/cloud-reconstruction",
    link: "Cloud reconstruction",
  },
  {
    title: "Bundle",
    text: "Write an Avatar Bundle v1: the splats, the GNM rig and a manifest with their digests.",
    href: "/docs/avatars/avatar-bundle",
    link: "Avatar Bundle v1",
  },
  {
    title: "Load and drive",
    text: "Load it in the app, create its driver, and feed it tracking, speech and pose each frame.",
    href: "/docs/avatars/driving-an-avatar",
    link: "Driving an avatar",
  },
];

const paths: { title: string; text: string; href: string }[] = [
  {
    title: "Decode splats in Rust",
    text: "Binary 3DGS PLY, Niantic SPZ v2 to v4 and the headerless 32-byte .splat format.",
    href: "/docs/getting-started/usage",
  },
  {
    title: "Pose with GNM Head and Body v4",
    text: "A Rust evaluator for Google’s parametric model, with fadeable bust and hand regions.",
    href: "/docs/capture/gnm-head",
  },
  {
    title: "Give it a voice",
    text: "Speech tracks drive the mouth on the same clock as the audio, with spatial voice detail.",
    href: "/docs/avatars/colocated-speech",
  },
  {
    title: "Keep face attachments",
    text: "Bind labelled splats to a mesh triangle, so attachments follow the surface they sit on.",
    href: "/docs/avatars/face-attachments",
  },
  {
    title: "Export for other renderers",
    text: "Hand the posed splats to an XR app’s own splat pass each frame, such as one built on Viro.",
    href: "/docs/avatars/splat-export",
  },
  {
    title: "Every export, typed",
    text: "Avatar, AvatarDriver, GaussianScene, GnmRig, RigBinding and GaussianView.",
    href: "/docs/reference/api",
  },
];

function Flow({ path }: { path: string[] }) {
  const gap = 360 / Math.max(1, path.length - 1);
  return (
    <svg className="flow" viewBox="0 0 440 120" aria-hidden="true">
      <path d={`M40 60H${40 + gap * (path.length - 1)}`} className="wire" />
      {path.map((name, i) => (
        <g key={name} transform={`translate(${40 + gap * i} 60)`}>
          <path
            d="M-20 -6 0 -16 20 -6 0 4Z"
            className={i === path.length - 1 ? "node me" : "node"}
          />
          <path d="M-20 -6V2L0 12V4ZM20 -6V2L0 12V4Z" className="node-side" />
          <text y="38">{name}</text>
        </g>
      ))}
    </svg>
  );
}

export default function HomePage() {
  const v = pins();

  return (
    <div className="home">
      <main id="main">
        <section className="hero" aria-labelledby="home-title">
          <div className="wrap">
            <div className="say">
              <p className="eyeline">
                {v.version} / React Native {v.reactNative} / Nitro Modules v1 /
                C ABI {v.abi}
              </p>
              <h1 id="home-title">Gaussian splat avatars for React Native</h1>
              <p className="intro">
                A Rust engine decodes splats, poses them with Google’s GNM Head
                and Body v4 model, and renders them natively with Metal or
                Vulkan. One driver per avatar blends tracking, speech and idle
                motion, so a person in a call looks alive.
              </p>
              <div className="actions">
                <Link
                  className="start"
                  href="/docs/getting-started/installation"
                >
                  Install GaussianExpo
                </Link>
                <Link href="/docs/avatars/avatar-bundle">
                  Load an Avatar Bundle
                </Link>
                <Link href="/docs/avatars/driving-an-avatar">
                  Drive an avatar
                </Link>
              </div>
              <p className="truth">
                Pre-release. CI launches the example on an Android emulator and
                an iOS simulator.
              </p>
            </div>
            <div className="art">
              <StackArt />
            </div>
          </div>
        </section>

        <section className="lab" aria-labelledby="flow-title">
          <div className="wrap">
            <div className="lab-title">
              <h2 id="flow-title">Load, drive, render</h2>
              <Link href="/docs/getting-started/usage">
                Read the usage guide
              </Link>
            </div>
            <p className="lab-lede">
              Three calls take an avatar from a folder on disk to a moving face
              on screen.
            </p>
            <div className="modes">
              <div className="choices" role="radiogroup" aria-label="Step">
                {stages.map((m, i) => (
                  <label key={m.id} className="choice">
                    <input
                      type="radio"
                      name="stage"
                      value={m.id}
                      defaultChecked={i === 0}
                    />
                    <span>{m.label}</span>
                  </label>
                ))}
              </div>
              {stages.map((m) => (
                <div key={m.id} className={`workspace mode-${m.id}`}>
                  <div className="stage">
                    <p className="live">Data path</p>
                    <Flow path={m.path} />
                    <h3>{m.title}</h3>
                    <p>{m.text}</p>
                    <Link className="more" href={m.href}>
                      Read more
                    </Link>
                  </div>
                  <div className="snippet">
                    <div className="snippet-head">
                      <span>{m.file}</span>
                    </div>
                    <pre className="source">
                      <code>
                        {m.code.map((line, i) => (
                          <span
                            className={
                              line.trimStart().startsWith("//") ? "ln cm" : "ln"
                            }
                            key={`${m.id}-${i}`}
                          >
                            {line || " "}
                          </span>
                        ))}
                      </code>
                    </pre>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </section>

        <section className="test" aria-labelledby="pipeline-title">
          <div className="wrap">
            <div className="lab-title">
              <h2 id="pipeline-title">From photographs to a talking avatar</h2>
              <Link href="/docs/reference/architecture">
                Read the architecture
              </Link>
            </div>
            <ol className="steps four">
              {steps.map((s) => (
                <li key={s.title}>
                  <h3>{s.title}</h3>
                  <p>{s.text}</p>
                  <Link className="more" href={s.href}>
                    {s.link}
                  </Link>
                </li>
              ))}
            </ol>
          </div>
        </section>

        <section className="proof" aria-labelledby="status-title">
          <div className="wrap">
            <div className="lab-title">
              <h2 id="status-title">What it does, and where it has run</h2>
              <Link href="/docs/getting-started/platform-matrix">
                Read the platform matrix
              </Link>
            </div>
            <div className="lower">
              <ul className="paths">
                {paths.map((c) => (
                  <li key={c.href + c.title}>
                    <Link href={c.href}>
                      <b>{c.title}</b>
                      <span>{c.text}</span>
                    </Link>
                  </li>
                ))}
              </ul>
              <table>
                <caption>Where each part has run</caption>
                <tbody>
                  <tr>
                    <th scope="row">CI</th>
                    <td>
                      Rust and JS tests, plus the example launched on an Android
                      API 35 emulator and an arm64 iOS simulator, with a check
                      that the persona appears and moves.
                    </td>
                  </tr>
                  <tr>
                    <th scope="row">Headset</th>
                    <td>
                      On a PICO 4 Ultra, Avatar and AvatarDriver animated two
                      avatars in the expo-pico persona call. Viro’s splat pass
                      drew them, not GaussianView.
                    </td>
                  </tr>
                  <tr>
                    <th scope="row">Not yet</th>
                    <td>
                      GaussianView on a physical phone, stereo headset
                      rendering, and published device performance budgets.
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
            <p className="pins">
              gaussianexpo {v.version} / Expo SDK {v.expoSdk} (example) / React
              Native {v.reactNative} / Nitro Modules {v.nitro} /
              GAUSSIAN_ABI_VERSION {v.abi}
            </p>
          </div>
        </section>
      </main>

      <footer className="foot">
        <div className="wrap">
          <span className="ep-mark">
            <b>
              gaussian<span>expo</span>
            </b>
          </span>
          <a href={repoUrl}>
            github.com/{gitConfig.user}/{gitConfig.repo}
          </a>
        </div>
      </footer>
    </div>
  );
}
