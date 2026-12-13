// SPDX-License-Identifier: MIT
import React, { useLayoutEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import {
  FluentProvider, webDarkTheme, webLightTheme, Button, Slider, Switch, Field, Input,
  MessageBar, MessageBarBody, Select, Spinner, Divider
} from '@fluentui/react-components';
import {
  ArrowLeft20Regular, Settings20Regular, ArrowSwap20Regular, Speaker220Regular,
  SpeakerMute20Regular, Open20Regular, Power20Regular, Edit20Regular, Delete20Regular,
  Add20Regular, ChevronRight20Regular, Bluetooth20Regular, Checkmark20Regular,
  Play20Filled, Stop20Filled, Wrench20Regular, Headphones20Regular,
} from '@fluentui/react-icons';

const host = window.chrome.webview;
const theme = matchMedia('(prefers-color-scheme: dark)');
const root = createRoot(document.getElementById('root'));
const send = (id, value = 0, text = '') => host.postMessage([id, value, text].join('|'));
const titles = { settings:'Settings', sets:'Hearing aids', new:'Add hearing aids',
  results:'Available pairs', sources:'Audio sources', setup:'Setup and recovery',
  details:'Device details' };
const sides = ['Left', 'Right'];

function Action({ id, title, snapshot, children, ...props }) {
  return <Button data-id={id} title={title} aria-label={title}
    onClick={() => send(id, snapshot == null ? 0 : snapshot | 256)}
    {...props}>{children}</Button>;
}
function Tool(props) { return <Action appearance="subtle" {...props}/>; }
function Preference({ id, checked, disabled, children }) {
  return <Switch labelPosition="before" label={children} checked={checked}
    disabled={disabled} onChange={() => send(id)} className="pref"/>;
}
function LinkRow({ id, icon, children }) {
  return <Action className="linkRow" appearance="subtle" id={id} icon={icon}>
    <span>{children}</span><ChevronRight20Regular/>
  </Action>;
}
function Notice({ m, home }) {
  const info = (!home || m.blocked || m.released) && m.info && m.info !== 'Stopped.' && m.info;
  const message = m.error || info;
  if (!message) return null;
  return <MessageBar intent={m.error ? 'error' : m.blocked ? 'warning' : 'info'}>
    <MessageBarBody>{message}</MessageBarBody>
  </MessageBar>;
}
function Battery({ side, value }) {
  const present = value != null;
  const low = present && value <= 20;
  return <div className={'battery' + (low ? ' low' : '')} role="img"
    aria-label={side + ' battery ' + (present ? value + '%' : 'unknown')}>
    <span>{side}</span>
    <span className="cells">{Array.from({length:10}, (_, n) =>
      <i key={n} className={n * 10 < value ? 'full' : ''}/>)}</span>
    <strong>{present ? value + '%' : '—'}</strong>
  </div>;
}
function Playback({ m, quick }) {
  const silent = !m.volume;
  const active = m.ready || m.released;
  const show = m.paired || m.busy;
  const primary = show ? 13 : quick ? 20 : 21;
  return <section className="panel player">
    <div className="row">
      <div className="status" role="status">
        <i className={'lamp lamp' + m.lamp}/>{show ? m.summary : 'No hearing aids selected'}
      </div>
      {!quick && <Tool id={35} icon={<ArrowSwap20Regular/>}>Audio sources</Tool>}
    </div>
    {show && <>
      <div className="pair">{sides.map((side,i) =>
        <Battery key={i} side={side} value={m.battery[i]}/>)}</div>
      <Divider/>
      <section className="volume">
        <div className="row"><b>Volume</b><strong>{m.volume}%</strong></div>
        <div className="rail">
          <Tool id={16} title={silent ? 'Unmute' : 'Mute'} aria-pressed={silent}
            snapshot={m.state} icon={silent ? <SpeakerMute20Regular/> : <Speaker220Regular/>}/>
          <div className="tracks">
            <Slider size="medium" min={0} max={100} value={m.volume}
              aria-label="Hearing aid volume" aria-valuetext={m.volume + '%'}
              onChange={(_,d) => send(15,d.value)}/>
            <div className="levels" aria-hidden="true">{m.levels.map((v,i) =>
              <div key={i}><i style={{width:(silent ? 0 : v) + '%'}}/></div>)}</div>
          </div>
        </div>
      </section>
    </>}
    <Notice m={m} home/>
    <div className="actions">
      {active && !m.stopping && <Action id={14} snapshot={m.state}>
        {m.blocked ? 'Use PC once' : m.released ? 'Resume on PC' : 'Release audio'}</Action>}
      {m.blocked && !m.stopping &&
        <Action id={49} snapshot={m.state} appearance="primary">Retry remote</Action>}
      <Action id={primary} snapshot={m.state} disabled={!m.canAct}
        icon={m.busy ? <Stop20Filled/> : show ? <Play20Filled/> : <Add20Regular/>}
        appearance={m.blocked ? 'secondary' : 'primary'}>
        {!show && quick ? 'Show dashboard' : m.primary}
      </Action>
    </div>
  </section>;
}

function Settings({ m }) {
  return <>
    <section className="panel">
      <LinkRow id={11} icon={<Headphones20Regular/>}>Hearing aids</LinkRow>
      <LinkRow id={35} icon={<ArrowSwap20Regular/>}>Audio sources</LinkRow>
      <LinkRow id={36} icon={<Wrench20Regular/>}>Setup and recovery</LinkRow>
    </section>
    <h2>Startup</h2>
    <section className="panel">
      <div className="row"><label htmlFor="signIn">At sign-in</label>
        <Select id="signIn" value={m.start} onChange={(_,d) => send(50+Number(d.value))}>
          {m.start < 0 && <option value="-1" disabled>Unavailable</option>}
          <option value="0">Off</option><option value="1">Dashboard</option><option value="2">Tray only</option>
        </Select>
      </div>
      <Preference id={48} checked={m.xbox} disabled={!m.xbox && m.start <= 0}>Xbox mode sign-in task</Preference>
      <Preference id={30} checked={m.auto} disabled={!m.paired}>Connect on startup</Preference>
      <Preference id={31} checked={m.wait} disabled={m.busy}>Wait for Windows audio</Preference>
    </section>
    <h2>Window</h2>
    <section className="panel">
      <Preference id={32} checked={m.tray}>Minimize to tray</Preference>
      <Preference id={33} checked={m.exit}>Exit when closing the window</Preference>
      <LinkRow id={46}>Taskbar settings</LinkRow>
    </section>
    <h2>Windows</h2>
    <section className="panel">
      <LinkRow id={34}>Windows startup apps</LinkRow>
      <LinkRow id={18}>Sound settings</LinkRow>
      <LinkRow id={17}>Volume mixer</LinkRow>
    </section>
  </>;
}
function Sources({ m }) {
  return <>
    <section className="panel">
      <Preference id={31} checked={m.wait} disabled={m.busy}>Wait for Windows audio</Preference>
      <Preference id={57} checked={m.wait || (!m.pause && m.defer)}
        disabled={m.busy || m.wait || m.pause}>Wait for playback at startup</Preference>
      <Preference id={55} checked={m.game} disabled={m.busy}>Switch for game and app audio</Preference>
    </section>
    <h2>Media remote</h2>
    <section className="panel">
      {m.saved ? <>
        <b>{m.remote || 'Saved remote'}</b>
        <Preference id={56} checked={m.pause} disabled={m.busy}>Pause remote media before connecting</Preference>
        <div className="actions">
          <Action id={54} disabled={m.busy}>Check remote</Action>
          <Action id={40} disabled={m.busy}>Forget remote</Action>
        </div>
      </> : <>
        <div className="row"><b>Direct playback</b>
          <Action id={40} icon={<Bluetooth20Regular/>} disabled={m.busy}>Find remotes</Action></div>
        {m.choices.map((name,i) =>
          <div className="row" key={i}><span>{name}</span>
            <Action id={10000+i} disabled={m.busy} title={'Enable remote for ' + name}>Enable remote</Action>
          </div>)}
      </>}
      {m.blocked && <div className="actions">
        <Action id={14} snapshot={m.state}>Use PC once</Action>
        <Action id={49} snapshot={m.state} appearance="primary">Retry remote</Action>
      </div>}
    </section>
  </>;
}
function Pairs({ m }) {
  return <>
    {m.pairs.map((p,i) => <section className="panel" key={i}>
      <div className="row">
        <b>{p.name}</b>
        <div className="tools">
          <Tool id={101+3*i} title={'Rename ' + p.name} icon={<Edit20Regular/>} disabled={m.busy}/>
          <Tool id={102+3*i} title={'Remove ' + p.name} icon={<Delete20Regular/>} disabled={m.busy}/>
        </div>
      </div>
      {!p.complete ? <span>Incomplete pair</span> : p.chosen ?
        <div className="selected"><Checkmark20Regular/>Selected</div> :
        <Action id={100+3*i} disabled={m.busy}>Select pair</Action>}
    </section>)}
    <div className="actions">
      {m.imports && <Action id={25} disabled={m.busy}>Copy saved pairs</Action>}
      <Action id={21} icon={<Add20Regular/>} appearance="primary" disabled={m.busy}>Add hearing aids</Action>
    </div>
  </>;
}
function Name({ m }) {
  const [name, setName] = useState(m.initial);
  return <form className="panel" onSubmit={e => {
    e.preventDefault();
    if (!m.busy && name.trim()) send(23,0,name.trim());
  }}>
    <Field label="Pair name" required>
      <Input maxLength={40} value={name} disabled={m.busy} onChange={(_,d) => setName(d.value)}/>
    </Field>
    <div className="actions">
      <Action id={3} type="button" disabled={m.busy}>Cancel</Action>
      <Button appearance="primary" type="submit" disabled={m.busy || !name.trim()}>{m.enroll ? 'Pair' : 'Save'}</Button>
    </div>
  </form>;
}
function Details({ m }) {
  const s = m.stats;
  const timing = s.release || [];
  const metrics = [
    ['Input peak', s.input], ['Start (ms)', s.start], ['Longest gap (ms)', s.gap],
    ['Late frames', s.late], ['Mono frames', s.mono], ['Capture gaps', s.gaps],
    ['Empty reads', s.empty], ['Dropped frames', s.drop], ['Guard (ms)', s.guard],
    ['Rechecks', s.checks], ['Scheduling', s.mmcss ? 'Audio' : 'Default'],
    ['Timer', s.timer ? 'Precise' : 'Standard'],
    ['Release links (ms)', timing[0]], ['Pause (ms)', timing[1]], ['Restore Bluetooth (ms)', timing[2]]
  ];
  return <>
    <section className="panel">
      <b>{m.pair}</b>
      <table><thead><tr><th>Audio</th><th>Left</th><th>Right</th></tr></thead><tbody>
        {Object.entries({'Frames':s.sent,'Active':s.active,'Missed':s.missed,'Peak':s.peak,
          'Signal (dBm)':s.signal}).map(([name,values]) =>
          <tr key={name}><th>{name}</th>{values.map((v,i) => <td key={i}>{v ?? '—'}</td>)}</tr>)}
      </tbody></table>
    </section>
    <section className="panel">{metrics.filter(([,v]) => v != null).map(([k,v]) =>
      <div key={k} className="row"><span>{k}</span><b>{v}</b></div>)}</section>
    {s.meta.map((data,i) => Object.keys(data).length > 0 &&
      <section className="panel" key={i}><h2>{sides[i]}</h2>
        {Object.entries(data).map(([k,v]) => <div key={k} className="row"><span>{k}</span><b>{v}</b></div>)}
      </section>)}
  </>;
}
function Screen({ m, view }) {
  switch(view) {
    case 'settings': return <Settings m={m}/>;
    case 'sources': return <Sources m={m}/>;
    case 'sets': return <Pairs m={m}/>;
    case 'new': return <section className="panel">
      <p>Put both hearing aids in pairing mode. Scanning temporarily disconnects other Bluetooth devices.</p>
      <Action id={22} appearance="primary" icon={<Bluetooth20Regular/>} disabled={m.busy}>Scan</Action>
    </section>;
    case 'results': return <section className="panel">
      {m.found.length === 0 && <span>No pairs found</span>}
      {m.found.map((label,i) => <LinkRow id={100+i} key={i}>{label}</LinkRow>)}
      <Action id={22} disabled={m.busy}>Scan again</Action>
    </section>;
    case 'edit': return <Name m={m}/>;
    case 'setup': return <section className="panel">
      <Action id={39} disabled={m.busy} appearance="primary">Run checks</Action>
      <Action id={38} disabled={m.busy}>Set up helper</Action>
      <Action id={37} disabled={m.busy}>Restore Bluetooth</Action>
      <Action id={44} disabled={m.busy}>Remove helper</Action>
    </section>;
    case 'details': return <Details m={m}/>;
  }
}
function Dashboard({ m, quick }) {
  const view = quick ? 'home' : m.view;
  const home = view === 'home';
  const title = home ? m.pair : view === 'edit' ? (m.enroll ? 'Name hearing aids' : 'Rename hearing aids') : titles[view];
  useLayoutEffect(() => {
    window.scrollTo(0,0);
    const id = quick ? 13 : m.focus || (home ? 13 : 3);
    const el = document.querySelector(view==='edit' ? 'input' : '[data-id="'+id+'"]:enabled')
      || document.querySelector(home ? '.actions button:enabled' : 'header button:enabled');
    el?.focus({preventScroll:true});
    if (view==='edit') el?.select?.();
  }, [view,quick]);
  return <main className={quick ? 'quick' : home ? 'home' : ''}>
    <div className="container">
      <header>
        {!home && <Tool id={3} title="Back" icon={<ArrowLeft20Regular/>}/>}
        <h1 title={title}>{title}</h1>
        {quick && <Tool id={20} title="Show dashboard" icon={<Open20Regular/>}/>}
        {home && <Tool id={12} title="Settings" icon={<Settings20Regular/>}>{!quick && 'Settings'}</Tool>}
        {quick && <Tool id={2} title="Exit OpenASHA" icon={<Power20Regular/>}/>}
      </header>
      {home ? <Playback m={m} quick={quick}/> : <>
        <Notice m={m}/>
        {m.busy && !m.ready && !m.waiting && !m.released &&
          <div className="row">
            <Spinner size="tiny" label={m.summary}/>
            {m.canAct && <Action id={13} snapshot={m.state}>{m.primary}</Action>}
          </div>}
        <Screen m={m} view={view}/>
      </>}
    </div>
  </main>;
}

let latest;
function render() {
  if (!latest) return;
  root.render(<FluentProvider theme={theme.matches ? webDarkTheme : webLightTheme}>
    <Dashboard quick={latest.quick} m={latest.model}/>
  </FluentProvider>);
}
function keypress(key) {
  const active = document.activeElement;
  if (key >= 2002 && key <= 2007) {
    const field = document.querySelector('input[type=text],input:not([type])');
    if (!field) return;
    field.focus();
    document.execCommand(['undo','cut','copy','paste','delete','selectAll'][key-2002]);
    return;
  }
  if (key & 4096) {
    if (active.matches('input[type=checkbox],button')) active.click();
    else if (active.matches('input[type=text],input:not([type])')) active.form?.requestSubmit();
    else if (active.matches('select')) active.focus();
    return;
  }
  if (!(key & 15)) return;
  const step = key & 5 ? -1 : 1;
  if ((key & 12) && active.matches('input[type=range]')) {
    send(15,Math.min(100,Math.max(0,latest.model.volume+step)));
    return;
  }
  if ((key & 12) && active.matches('select')) {
    send(50+Math.min(2,Math.max(0,latest.model.start+step)));
    return;
  }
  const all = [...document.querySelectorAll('button:enabled,input:enabled,select:enabled')];
  if (all.length) all[(all.indexOf(active)+step+all.length)%all.length].focus();
}
document.addEventListener('keydown', e => {
  if (e.key === 'Escape' && !e.isComposing) { e.preventDefault(); send(3); }
});
theme.addEventListener('change',render);
host.addEventListener('message', ({ data }) => {
  if (typeof data === 'string') {
    const field = document.querySelector('form input:enabled');
    if (!field) return;
    field.focus();
    document.execCommand('insertText',false,data);
  } else if (data.key != null) keypress(data.key);
  else if (data.model) { latest = data; render(); }
});
host.postMessage('ready');
