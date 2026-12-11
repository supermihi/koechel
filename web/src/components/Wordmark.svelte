<!-- The Köchel wordmark, in its light or dark version by the colour scheme. -->
<script lang="ts">
  import light from "../../../assets/logo/koechel-wordmark.svg";
  import dark from "../../../assets/logo/koechel-wordmark-dark.svg";

  let { class: cls = "" }: { class?: string } = $props();
</script>

<picture>
  <source srcset={dark} media="(prefers-color-scheme: dark)" />
  <img src={light} alt="Köchel" class={cls} />
</picture>
