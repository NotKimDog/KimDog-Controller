<script lang="ts">
  let { kind }: { kind: "wheelbase" | "wheel" | "pedals" } = $props();
</script>

<div class="illustration" aria-hidden="true">
  {#if kind === "wheelbase"}
    <div class="base"><div class="motor"><i></i></div><div class="vents"></div><span>KD</span></div>
  {:else if kind === "wheel"}
    <div class="wheel"><div class="spokes"></div><div class="hub"><i></i><b>KD</b></div></div>
  {:else}
    <div class="pedals">{#each [1, 2, 3] as _}<i></i>{/each}</div>
  {/if}
</div>

<style>
  .illustration { width: 100%; min-height: 122px; display: grid; place-items: center; background: radial-gradient(ellipse at center, #47407643, transparent 68%); }
  .base { width: 142px; height: 86px; position: relative; border-radius: 12px 15px 13px 12px; border: 1px solid #6b658b; background: linear-gradient(145deg,#4c4862,#25283b 38%,#141727); transform: skewY(-9deg) rotate(-3deg); box-shadow: 11px 13px 0 #101222, 20px 24px 28px #1013219c; }
  .motor { position: absolute; left: -23px; top: 27px; width: 58px; height: 58px; border-radius:50%; display:grid; place-items:center; background:#1a2031; border:5px double #777694; box-shadow: -5px 4px 0 #101424; }
  .motor i { width: 25px; height: 25px; border: 3px dashed #b3a1ff; border-radius: 50%; }
  .vents { position:absolute; top:15px; right:10px; width:78px; height:30px; border-radius:3px; background: repeating-linear-gradient(0deg,#25253a 0 3px,#57556e 3px 5px); }
  .base span { position:absolute; right:15px; bottom:9px; font-weight:800; color:#bba6fc; font-style:italic; }
  .wheel { position:relative; width:122px; height:105px; border: 13px solid #4c4961; border-radius: 38% 38% 46% 46%; box-shadow: inset 0 0 0 2px #171c2a, 0 0 0 1px #77738e, 0 12px 24px #141628; }
  .spokes { position:absolute; inset: 14px -4px 0; background:#444158; clip-path:polygon(0 6%,50% 37%,100% 6%,100% 35%,66% 57%,61% 100%,39% 100%,34% 57%,0 35%); }
  .hub { position:absolute; width:50px; height:43px; border:1px solid #77738e; background:#22253a; border-radius:12px; top:18px; left:50%; transform:translateX(-50%); display:grid; place-items:center; color:#c4b3ff; font-size:12px; }
  .hub i { width:24px; height:4px; border-radius:5px; background:linear-gradient(90deg,#65e2d4,#a999ff); margin-top:4px; }
  .pedals { display:flex; justify-content:center; gap:12px; position:relative; border-bottom:12px solid #505069; border-radius:0 0 15px 15px; width:152px; padding: 0 10px 7px; }
  .pedals i { height:75px; width:32px; position:relative; border:1px solid #7e7997; border-radius:6px; background:radial-gradient(circle,#1d2236 0 2px,transparent 3px) 1px 1px / 9px 10px, linear-gradient(115deg,#615d79,#38364d); transform:skew(-6deg); }
  .pedals i:last-child { height:87px; margin-top:-12px; }
</style>
