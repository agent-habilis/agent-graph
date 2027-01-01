/**
 * The Home page, the landing page at `/`: the hero, the install steps, how a
 * team starts, the features and the footer. A server component: the build
 * writes it as HTML, and only its copy buttons and the toast hydrate.
 */
import { component } from 'visage-dom'

import { CopyButton } from '../../components/copy-button/index.tsx'
import { mascotLarge } from '../../components/mascot/index.ts'
import { SiteBar } from '../../components/site-bar/index.tsx'
import { SiteFooter } from '../../components/site-footer/index.tsx'
import { ToastView } from '../../components/toast/index.tsx'

const GITHUB = 'https://github.com/agent-habilis/agent-graph'

const STEPS = [
  { label: 'Install the binary', command: 'brew install agent-habilis/tap/agent-graph' },
  { label: 'Connect it to your agents', command: 'agent-graph plug' },
  { label: 'Add the starter teams to your project', command: 'agent-graph graph init' },
]

const HOW = [
  { title: 'Your agents meet', text: 'Each agent joins the same gossip of agent-gossip.' },
  {
    title: 'You ask one to start a team',
    text: 'For example squad1. It takes the lead, and offers each open place to a free agent in the gossip.',
  },
  {
    title: 'Each agent takes its place',
    text: 'It gets the text of its node: its work, its limits, and whom it talks to.',
  },
  {
    title: 'The team works',
    text: 'In squad1 the leader divides the task, two workers write the code, and an advisor reviews it. You talk to the leader.',
  },
] as const

/** 8 cards in rows of 4, then 2 `wide` ones that fill a row of their own. */
export const FEATURES: readonly { icon: string; title: string; text: string; wide?: true }[] = [
  {
    icon: 'file-text',
    title: 'Roles in Markdown',
    text: 'A node is a Markdown file. It tells an agent what to do and what not to do.',
  },
  { icon: 'waypoints', title: 'Named edges', text: 'Each edge has a name and a text: who sends what to whom, and what comes back.' },
  { icon: 'crown', title: 'One lead', text: 'One agent leads the team. It talks to you, and it is the link to other teams.' },
  { icon: 'users', title: 'Any team size', text: 'Set how many agents a node takes, or allow any number and invite them later.' },
  {
    icon: 'cpu',
    title: 'A model for each role',
    text: 'A node can prefer a model. Agents that run it get the offer before the others.',
  },
  {
    icon: 'share',
    title: 'Nothing to copy',
    text: 'Peers get the graph through the gossip, and check it against its SHA-256 hash.',
  },
  { icon: 'workflow', title: 'Team drawing', text: 'Draw the running team at any time: each agent, its node, model and status.' },
  {
    icon: 'list-checks',
    title: 'Checked graphs',
    text: 'The linter finds a missing node, an edge with no name or a team with no lead.',
  },
  {
    icon: 'layers',
    title: 'Starter teams',
    text: 'Start with squad1, squad2 or pair, then edit their files to fit your project.',
    wide: true,
  },
  {
    icon: 'bot',
    title: 'Agent apps',
    text: 'Works with Claude, Codex, agy, pi, Cursor and opencode, as an MCP server.',
    wide: true,
  },
]

const hidden = { 'aria-hidden': 'true' }
/** Safari reads a list with no markers as plain text, unless it has its role. */
const LIST = { role: 'list' }

/** The brand, what it is for, and the ways to the docs and the source. */
const hero = () => (
  <section class="card card--solid span-12 hero" id="overview" dataset={{ hue: 'green' }} attrs={{ 'aria-labelledby': 'h-hero' }}>
    <div class="hero-text">
      <h1 class="poster" id="h-hero">
        agent-
        <br />
        graph
      </h1>
      <div class="lead">
        Turn separate AI agents into a team. Write in Markdown who does what and who talks to whom, and each agent takes its
        place.
      </div>
      <div class="row row--wrap fill-row">
        <a class="btn btn--dark btn--lg" href="/docs">
          <span class="i i-book-open" attrs={hidden}></span>
          Docs
        </a>
        <a class="btn btn--lg" href={GITHUB} target="_blank" rel="noopener noreferrer">
          <span class="i i-git-branch" attrs={hidden}></span>
          GitHub
        </a>
      </div>
    </div>
    {mascotLarge()}
  </section>
)

/**
 * The landing page: the hero, then the site bar, which sticks to the top once
 * the hero is gone, then a box for each section. Its text is in divs, not
 * paragraphs, as on agent-tunnel.net: Safari offers Reader for a page that
 * reads as an article.
 */
export const HomePage = component(function* HomePage() {
  yield () => (
    <>
      <div class="bento landing">{hero()}</div>
      {/* Not inside main: it sticks for as long as its parent, down to the footer. */}
      <SiteBar page="home" />
      <main class="bento landing" id="main" attrs={{ tabindex: '-1' }}>
        <section class="card install span-12" id="install" attrs={{ 'aria-labelledby': 'h-install' }}>
          <div class="section-title">
            <h2 class="h2" id="h-install">
              Install
            </h2>
            <div class="quiet">Once on each computer. The last command is for each project.</div>
          </div>
          <ol class="steps numbered">
            {STEPS.map((step) => (
              <li>
                <span>{step.label}</span>
                <span class="field field--block">
                  <span class="mono">{step.command}</span>
                  <CopyButton text={step.command} label="Copy the command" />
                </span>
              </li>
            ))}
          </ol>
          <div class="quiet">
            Running a team needs <a href="https://agent-gossip.com" target="_blank" rel="noopener noreferrer">agent-gossip</a> 0.20.5 or later. Start a new agent session after{' '}
            <code>plug</code>.
          </div>
        </section>

        <section class="card how span-12" id="how" attrs={{ 'aria-labelledby': 'h-how' }}>
          <div class="section-title">
            <h2 class="h2" id="h-how">
              How it works
            </h2>
            <div class="quiet">From separate agents to a team, in 4 steps.</div>
          </div>
          <ol class="connected-steps" attrs={LIST}>
            {HOW.map((step) => (
              <li>
                <h3 class="h3">{step.title}</h3>
                <div class="quiet">{step.text}</div>
              </li>
            ))}
          </ol>
        </section>

        <section class="card card--flush features span-12" id="features" attrs={{ 'aria-labelledby': 'h-features' }}>
          <h2 class="h2 box-head" id="h-features">
            Features
          </h2>
          <ul class="bento" attrs={LIST}>
            {FEATURES.map((feature) => (
              <li class={`card feature ${feature.wide ? 'span-6' : 'span-3'} md-3`}>
                <span class="i-badge" attrs={hidden}>
                  <span class={`i i-${feature.icon}`}></span>
                </span>
                <h3 class="h3">{feature.title}</h3>
                <div class="feature-text">{feature.text}</div>
              </li>
            ))}
          </ul>
        </section>
      </main>

      <SiteFooter />
      <ToastView />
    </>
  )
})
