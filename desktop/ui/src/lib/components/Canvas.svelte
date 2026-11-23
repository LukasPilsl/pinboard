<script lang="ts"></script>
<!-- Empty canvas placeholder; the SVG board/breadboard renderer lands here later. -->
<main class="canvas" data-testid="canvas">
  <p>Board and breadboard appear here</p>
</main>

<style>
  .canvas {
    flex: 1;
    display: grid;
    place-items: center;
    background-color: var(--canvas);
    background-image: radial-gradient(circle, var(--canvas-dot) 1.2px, transparent 1.3px);
    background-size: 24px 24px;
  }
  p {
    margin: 0;
    padding: 8px 16px;
    border-radius: var(--radius-pill);
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--text-3);
    box-shadow: var(--shadow-sm);
  }
</style>
