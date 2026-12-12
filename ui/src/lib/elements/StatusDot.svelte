<script lang="ts">
  let { tone = 'green' } = $props();
</script>

<span class="dot" class:green={tone === 'green'} class:yellow={tone === 'yellow'} class:red={tone === 'red'}></span>

<style>
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
  }
  .green {
    background: var(--green);
  }
  .yellow {
    background: var(--yellow);
  }
  .red {
    background: var(--red);
  }
</style>
