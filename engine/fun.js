// Pure animation helpers. Pass elapsed time to replay the same effect.
const ILoveFunStuff = Object.freeze({
  Spirograph(turns, lobes=5, depth=0.4) {
    if(![turns,lobes,depth].every(Number.isFinite))throw RangeError("Expected finite spirograph parameters");
    const t=turns*2*Math.PI, s=(lobes-1)*t;
    return new Vector3(Math.cos(t)+depth*Math.cos(s),Math.sin(t)-depth*Math.sin(s),0);
  },
  Confetti(seconds,count=32,seed=1) {
    if(!Number.isFinite(seconds)||seconds<0||!Number.isInteger(count)||count<0||count>4096||!Number.isInteger(seed))
      throw RangeError("Expected nonnegative time, 0 to 4096 pieces and an integer seed");
    const rand=()=>((seed=(Math.imul(seed,1664525)+1013904223)>>>0)/4294967296);
    return Array.from({length:count},()=>{
      const theta=rand()*Math.PI*2, r=(1+rand()*4)*seconds;
      return new Vector3(r*Math.cos(theta),(4+rand()*6-4.905*seconds)*seconds,r*Math.sin(theta));
    });
  },
  Scramble(text,progress,frame=0) {
    if(typeof text!=="string"||![progress,frame].every(Number.isFinite)) throw TypeError("Expected text and finite progress and frame");
    const chars=Array.from(text), alphabet="0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    return chars.map((c,i)=>i<Math.floor(chars.length*progress)||/\s/.test(c)?c:
      alphabet[Math.abs(Math.imul(i+11,127)^Math.imul(frame,7919))%alphabet.length]).join("");
  }
});
