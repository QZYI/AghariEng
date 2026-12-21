// From the repository root, run cargo build, then node AGENTS/engine/circuit.cjs.
// Uses a separate editor process. The two forced roll scenarios live only in Play.
const { spawn } = require("node:child_process");
const assert = require("node:assert/strict");
const readline = require("node:readline");
const executable = "target/debug/aghari-engine" + (process.platform === "win32" ? ".exe" : "");
const editor = spawn(executable, ["--agent"], { stdio: ["pipe", "pipe", "inherit"] });
const replies = readline.createInterface({input: editor.stdout})[Symbol.asyncIterator]();

async function send(op, args = {}) {
  editor.stdin.write(JSON.stringify({op, ...args}) + "\n");
  const reply = await replies.next();
  assert(!reply.done, "Editor exited during " + op);
  const {ok, result, error} = JSON.parse(reply.value);
  assert(ok, op + " failed: " + error);
  return result;
}

const inspect = () => send("inspect");
const wait = frames => send("measure", {frames});
const entity = (s, name) => s.entities.find(e => e.name === name);
const position = (s, name = "Runner") => entity(s, name).transform.position;
const label = (s, id, hud = "Ball Funnel HUD") =>
  entity(s, hud).components.canvas.children.find(c => c.id === id).text;
const input = (key, down) => send("play_input", {code: "Key." + key, down});
async function press(key) {
  await input(key, true);
  await input(key, false);
  await wait(8);
}

async function exercise() {
  const name = "Capsule Circuit";
  assert((await send("scenes")).includes(name));
  await send("resize", {width: 1540, height: 940});
  await send("open_scene", {name});
  await send("key", {key: "Escape"});
  await wait(5);
  await send("play");
  await wait(35);
  await send("capture", {name: "circuit-start", editor: true});
  await wait(12);
  console.log("Spawn", await wait(180));

  // Jump the first obstacle and stop within reach of the token slot.
  await input("W", true);
  let jumped = false;
  for (let frame = 0; frame < 300; frame++) {
    await wait(2);
    const [, y, z] = position(await inspect());
    if (z > -7.6 && !jumped) {
      await press("Space");
      jumped = true;
    }
    if (z > -3.85) break;
  }
  await input("W", false);
  await wait(105);
  const landed = position(await inspect());
  assert(jumped && landed[2] > -4 && landed[1] < 1, "Failed to clear hurdle");

  await press("T");
  let s = await inspect();
  assert.equal(s.scene, "Ball Funnel");
  const id = entity(s, "Ball Funnel HUD").id;
  for (let i = 0; i < 180 && +label(s, "collected") < 30; i++) {
    if (+label(s, "in-play") <= 11) await send("press_button", {id, key: "spawn-five"});
    await wait(70);
    s = await inspect();
    const count = +label(s, "collected");
    assert(label(s, "ticket").startsWith(count % 30 + " / 30"));
    assert(label(s, "ticket").includes(Math.floor(count / 30) + " TOKENS"));
  }
  assert(+label(s, "collected") >= 30, "Collector timed out");
  console.log("Collector", label(s, "ticket"));
  await press("T");
  s = await inspect();
  assert.equal(s.scene, name);
  assert(Math.abs(position(s)[2] - landed[2]) < 0.1);
  assert.equal(label(s, "balance", "Circuit HUD"), "1 TOKEN");

  // Test spending the earned token and moving to a different station.
  await send("console", {source: "globalThis.savedRoll=Math.random; Math.random=()=>0.8; 'miss test'"});
  const before = position(s, "Capsule kiosk");
  await press("E");
  s = await inspect();
  assert.notDeepEqual(position(s, "Capsule kiosk"), before);
  assert.equal(label(s, "balance", "Circuit HUD"), "0 TOKENS");
  assert.equal(entity(s, "Runner").components.properties.item, "Blue pearl");
  await send("console", {source: "Math.random=savedRoll; 'roll restored'"});

  // Enter a third-attempt state to check the guaranteed prize.
  await press("T");
  await send("console", {source: "Scene.Switch('Capsule Circuit',{...Scene.Parameters,tokens:1,location:0,tries:2,position:[0,.9,-3.6],yaw:0,pitch:.1})"});
  await wait(24);
  assert.equal(entity(await inspect(), "Runner").components.properties.item, "Blue pearl");
  await press("E");
  const props = entity(await inspect(), "Runner").components.properties;
  assert.equal(props.item, "Sun Core");
  assert.equal(props.won, true);
  await send("capture", {name: "circuit-win", editor: true});
  await send("stop");
  s = await inspect();
  assert.equal(s.scene, name);
  assert(s.console.some(line => line.includes("roll restored")));
  await send("play");
  await wait(3);
  assert(!(await inspect()).console.some(line => line.includes("roll restored")));
  await send("stop");
  console.log("Hurdle, transfer, token, relocation, prize and console checks passed.");
  await send("quit");
}

exercise().catch(error => {
  console.error(error);
  process.exitCode = 1;
}).finally(() => editor.stdin.end());
