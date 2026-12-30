<script lang="ts">
  // The start screen: every tool, by category, searchable.
  import { createEventDispatcher } from "svelte";
  import Star from "@lucide/svelte/icons/star";
  import SearchIcon from "@lucide/svelte/icons/search";
  import ToolIcon from "$lib/components/ToolIcon.svelte";
  import { CATEGORIES, TOOL_CARDS, searchTools, type Category, type ToolCard } from "$lib/toolbox";
  import { favorites, recentTools, toggleFavorite } from "$lib/toolPrefs";

  let selected = $state<Category | "all">("all");
  let query = $state("");

  const matches = $derived(searchTools(query));
  const shown = $derived(selected === "all" ? matches : matches.filter((c) => c.cat === selected));
  const count = (cat: Category | "all") =>
    cat === "all" ? matches.length : matches.filter((c) => c.cat === cat).length;

  const cards = (ids: readonly string[]) => ids.flatMap((id) => TOOL_CARDS.find((c) => c.id === id) ?? []);
  // Your own tools come first, but only on the full, unfiltered page.
  const mine = $derived(
    query.trim() || selected !== "all"
      ? []
      : [
          { id: "favorites", label: "Favorites", cards: cards($favorites) },
          { id: "recent", label: "Recently used", cards: cards($recentTools.filter((id) => !$favorites.includes(id)).slice(0, 4)) },
        ],
  );

  // Searching gives one ranked list; browsing keeps the categories apart.
  const sections = $derived<{ id: string; label: string; cards: ToolCard[] }[]>(
    query.trim()
      ? [{ id: "results", label: "", cards: shown }]
      : [...mine, ...CATEGORIES.map((c) => ({ ...c, cards: shown.filter((t) => t.cat === c.id) }))].filter(
          (s) => s.cards.length > 0,
        ),
  );

  const dispatch = createEventDispatcher<{ open: { id: string } }>();
  const pick = (id: string) => dispatch("open", { id });

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Enter" && query.trim() && shown.length > 0) pick(shown[0].id);
    else if (e.key === "Escape" && query) {
      e.stopPropagation();
      query = "";
    }
  }
</script>

<div class="toolbox">
  <header class="head">
    <div>
      <h1 class="tool-title">What do you need to do?</h1>
      <p class="subtitle">{TOOL_CARDS.length} tools, all running on this computer. Drop a PDF here to open it.</p>
    </div>
    <div class="search">
      <span class="search-icon"><SearchIcon size={16} aria-hidden="true" /></span>
      <input
        type="search"
        placeholder="Search tools…"
        bind:value={query}
        onkeydown={onSearchKey}
        aria-label="Search tools"
      />
    </div>
  </header>

  <div class="chips" role="group" aria-label="Filter tools by category">
    {#each [{ id: "all" as const, label: "All" }, ...CATEGORIES] as c (c.id)}
      <button
        type="button"
        class="chip"
        class:active={selected === c.id}
        aria-pressed={selected === c.id}
        onclick={() => (selected = c.id)}
      >
        {c.label} <span class="num">{count(c.id)}</span>
      </button>
    {/each}
  </div>

  {#each sections as s (s.id)}
    <section aria-label={s.label || "Search results"}>
      {#if s.label}<h2>{s.label}</h2>{/if}
      <div class="grid">
        {#each s.cards as t (t.id)}
          {@const starred = $favorites.includes(t.id)}
          <div class="cell">
            <button class="tile" onclick={() => pick(t.id)}>
              <span class="ic"><ToolIcon id={t.id} size={19} /></span>
              <span class="words">
                <span class="name">{t.label}</span>
                <span class="blurb">{t.blurb}</span>
              </span>
            </button>
            <button
              class="star"
              class:on={starred}
              aria-pressed={starred}
              aria-label={`Keep ${t.label} in favorites`}
              title={starred ? "Remove from favorites" : "Add to favorites"}
              onclick={() => toggleFavorite(t.id)}
            ><Star size={15} fill={starred ? "currentColor" : "none"} aria-hidden="true" /></button>
          </div>
        {/each}
      </div>
    </section>
  {/each}

  {#if shown.length === 0}
    <div class="empty">
      <p>No tools match “{query.trim()}”{selected === "all" ? "" : " in this category"}.</p>
      <button onclick={() => { query = ""; selected = "all"; }}>Show all tools</button>
    </div>
  {/if}
</div>

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px 24px;
    margin-bottom: 12px;
  }
  .search {
    position: relative;
    flex: 0 1 300px;
    min-width: 200px;
  }
  .search-icon {
    position: absolute;
    inset-inline-start: 12px;
    top: 50%;
    display: inline-flex;
    transform: translateY(-50%);
    color: var(--text-3);
    pointer-events: none;
  }
  .search input {
    width: 100%;
    padding-block: 10px;
    padding-inline-start: 36px;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 6px;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 12px;
    border-radius: 999px;
    background: transparent;
    color: var(--text-2);
    font-size: 12.5px;
    font-weight: 500;
  }
  .chip:hover {
    color: var(--text);
  }
  .chip .num {
    color: var(--text-3);
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .chip.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--text);
  }
  .chip.active .num {
    color: var(--accent-text);
  }

  h2 {
    margin: 22px 0 10px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
  }
  section:first-of-type h2 {
    margin-top: 18px;
  }
  section[aria-label="Search results"] {
    margin-top: 18px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(248px, 1fr));
    gap: 10px;
  }
  .cell {
    position: relative;
    display: grid;
  }
  .star {
    position: absolute;
    top: 7px;
    inset-inline-end: 7px;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    padding: 0;
    background: transparent;
    border: 0;
    border-radius: var(--r-sm);
    color: var(--text-3);
    opacity: 0;
    transition: opacity 0.12s ease, color 0.12s ease;
  }
  .cell:hover .star,
  .star:focus-visible,
  .star.on {
    opacity: 1;
  }
  .star:hover,
  .star.on {
    background: transparent;
    color: var(--accent-text);
  }
  .tile {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 13px 34px 13px 14px;
    background: var(--bg-2);
    border-radius: var(--r-lg);
    text-align: start;
    transition: background 0.12s ease, border-color 0.12s ease;
  }
  .tile:hover {
    background: var(--bg-3);
    border-color: color-mix(in srgb, var(--accent) 55%, var(--border));
  }
  .ic {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .words {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .name {
    font-size: 13.5px;
    font-weight: 600;
    color: var(--text);
  }
  .blurb {
    font-size: 12px;
    line-height: 1.45;
    color: var(--text-2);
  }
  .empty {
    margin: 48px auto;
    text-align: center;
    color: var(--text-2);
  }
  .empty button {
    margin-top: 6px;
  }
</style>
