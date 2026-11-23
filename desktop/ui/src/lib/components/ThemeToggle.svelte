<script lang="ts">
  import { Sun, Moon } from '@lucide/svelte';
  import { theme, toggleTheme } from '../theme.svelte';
  import IconButton from './IconButton.svelte';
</script>

<IconButton
  icon={theme.value === 'dark' ? Sun : Moon}
  label={theme.value === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
  onclick={toggleTheme}
/>
