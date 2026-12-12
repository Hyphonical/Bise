<script lang="ts">
  let { children } = $props();
</script>

<div class="row">
  {@render children()}
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }
</style>
