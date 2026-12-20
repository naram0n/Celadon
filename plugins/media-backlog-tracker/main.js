/*
THIS IS THE COMPILED PLUGIN ENTRY POINT.
Readable/annotated source lives in src/*.ts — this file is the hand-transpiled
CommonJS equivalent, written because this build environment has no network
access to npm. On a machine with npm access, `npm install && npm run build`
will regenerate this file from src/ via esbuild instead.
*/
"use strict";

const obsidian = require("obsidian");

// Only affects mouse-wheel/trackpad scrolling (the `wheel` event never fires
// for touch scrolling), so this is desktop-only by construction.
const WHEEL_SCROLL_MULTIPLIER = 3;

/* ---------------- parser ---------------- */

const LINE_RE = /^-\s\[([ xX])\]\s+(.*)$/;
const TYPE_RE = /#(movie|tv|book|game)\b/i;
const YEAR_RE = /\((\d{4})\)/;

function parseMediaList(source) {
	const items = [];
	for (const rawLine of source.split("\n")) {
		const line = rawLine.trim();
		if (!line) continue;
		const lineMatch = line.match(LINE_RE);
		if (!lineMatch) continue;
		const done = lineMatch[1].toLowerCase() === "x";
		let rest = lineMatch[2];

		const typeMatch = rest.match(TYPE_RE);
		if (!typeMatch) continue;
		const type = typeMatch[1].toLowerCase();
		rest = rest.replace(typeMatch[0], "").trim();

		let year;
		const yearMatch = rest.match(YEAR_RE);
		if (yearMatch) {
			year = yearMatch[1];
			rest = rest.replace(yearMatch[0], "").trim();
		}

		const title = rest.replace(/\*\*/g, "").replace(/#\S+/g, "").trim();
		if (!title) continue;

		items.push({ raw: rawLine, title, year, type, done });
	}
	return items;
}

/* ---------------- cover art resolvers ---------------- */

async function resolveMovieOrTv(item, apiKey) {
	if (!apiKey) return null;
	const endpoint = item.type === "tv" ? "tv" : "movie";
	const params = new URLSearchParams({ api_key: apiKey, query: item.title });
	if (item.year) params.set("year", item.year);

	const res = await obsidian.requestUrl({
		url: `https://api.themoviedb.org/3/search/${endpoint}?${params.toString()}`,
		throw: false,
	});
	const posterPath = res.json && res.json.results && res.json.results[0] && res.json.results[0].poster_path;
	return posterPath ? `https://image.tmdb.org/t/p/w342${posterPath}` : null;
}

async function resolveBook(item) {
	const params = new URLSearchParams({ title: item.title, limit: "1" });
	const res = await obsidian.requestUrl({
		url: `https://openlibrary.org/search.json?${params.toString()}`,
		throw: false,
	});
	const doc = res.json && res.json.docs && res.json.docs[0];
	if (!doc) return null;

	if (doc.cover_i) return `https://covers.openlibrary.org/b/id/${doc.cover_i}-M.jpg`;
	if (doc.isbn && doc.isbn[0]) return `https://covers.openlibrary.org/b/isbn/${doc.isbn[0]}-M.jpg`;
	return null;
}

async function resolveGame(item, apiKey) {
	if (!apiKey) return null;
	const headers = { Authorization: `Bearer ${apiKey}` };

	const searchRes = await obsidian.requestUrl({
		url: `https://www.steamgriddb.com/api/v2/search/autocomplete/${encodeURIComponent(item.title)}`,
		headers,
		throw: false,
	});
	const gameId = searchRes.json && searchRes.json.data && searchRes.json.data[0] && searchRes.json.data[0].id;
	if (!gameId) return null;

	const gridRes = await obsidian.requestUrl({
		url: `https://www.steamgriddb.com/api/v2/grids/game/${gameId}?dimensions=600x900`,
		headers,
		throw: false,
	});
	return (gridRes.json && gridRes.json.data && gridRes.json.data[0] && gridRes.json.data[0].url) || null;
}

async function resolveCover(item, keys) {
	try {
		switch (item.type) {
			case "movie":
			case "tv":
				return await resolveMovieOrTv(item, keys.tmdbApiKey);
			case "book":
				return await resolveBook(item);
			case "game":
				return await resolveGame(item, keys.steamGridDbApiKey);
			default:
				return null;
		}
	} catch (err) {
		console.error(`Media Backlog Tracker: cover lookup failed for "${item.title}"`, err);
		return null;
	}
}

/* ---------------- settings ---------------- */

const DEFAULT_SETTINGS = {
	tmdbApiKey: "",
	steamGridDbApiKey: "",
	coverCache: {},
};

class MediaTrackerSettingTab extends obsidian.PluginSettingTab {
	constructor(app, plugin) {
		super(app, plugin);
		this.plugin = plugin;
	}

	display() {
		const { containerEl } = this;
		containerEl.empty();

		containerEl.createEl("h2", { text: "Media Backlog Tracker" });
		containerEl.createEl("p", {
			text: "Cover art is fetched live and only the resolved URL is cached — no images are ever written into your vault.",
		});

		// --- TMDB ---
		new obsidian.Setting(containerEl)
			.setName("TMDB API key")
			.setDesc("Required for movie & TV covers.")
			.addText((text) =>
				text
					.setPlaceholder("API key (v3 auth)")
					.setValue(this.plugin.settings.tmdbApiKey)
					.onChange(async (value) => {
						this.plugin.settings.tmdbApiKey = value.trim();
						await this.plugin.saveSettings();
					})
			);

		const tmdbGuide = containerEl.createDiv({ cls: "mbt-setup-guide" });
		tmdbGuide.createEl("strong", { text: "Getting a TMDB key" });
		const tmdbSteps = tmdbGuide.createEl("ol");
		tmdbSteps.createEl("li", { text: "Create a free account at themoviedb.org." });
		tmdbSteps.createEl("li", { text: "Go to Settings → API (themoviedb.org/settings/api)." });
		tmdbSteps.createEl("li", {
			text: 'Click "Create" under API, choose the Developer option, and fill in the short form — app name and URL can be anything, e.g. "Obsidian plugin" / personal use.',
		});
		tmdbSteps.createEl("li", {
			text: 'Once approved (usually instant), copy the value labeled "API Key (v3 auth)". This plugin needs that one — not the longer "API Read Access Token".',
		});
		tmdbSteps.createEl("li", { text: "Paste it into the field above." });

		// --- SteamGridDB ---
		new obsidian.Setting(containerEl)
			.setName("SteamGridDB API key")
			.setDesc("Required for game covers.")
			.addText((text) =>
				text
					.setPlaceholder("API key")
					.setValue(this.plugin.settings.steamGridDbApiKey)
					.onChange(async (value) => {
						this.plugin.settings.steamGridDbApiKey = value.trim();
						await this.plugin.saveSettings();
					})
			);

		const sgdbGuide = containerEl.createDiv({ cls: "mbt-setup-guide" });
		sgdbGuide.createEl("strong", { text: "Getting a SteamGridDB key" });
		const sgdbSteps = sgdbGuide.createEl("ol");
		sgdbSteps.createEl("li", { text: "Create a free account at steamgriddb.com." });
		sgdbSteps.createEl("li", {
			text: "Open Profile → Preferences → API (steamgriddb.com/profile/preferences/api).",
		});
		sgdbSteps.createEl("li", { text: 'Click "Generate API Key" (or "Create" if you don\'t have one yet).' });
		sgdbSteps.createEl("li", {
			text: "Copy the key and paste it into the field above. It calls SteamGridDB's v2 REST API directly, so there's no separate version to pick.",
		});

		containerEl.createEl("p", {
			text: "Books use Open Library, which needs no API key at all.",
			cls: "setting-item-description",
		});

		// --- Cache ---
		new obsidian.Setting(containerEl)
			.setName("Clear cover art cache")
			.setDesc(
				"Forces every item to be re-looked-up on next render. Useful after fixing a typo in a title, or if a wrong cover got matched."
			)
			.addButton((btn) =>
				btn.setButtonText("Clear cache").onClick(async () => {
					this.plugin.settings.coverCache = {};
					await this.plugin.saveSettings();
					new obsidian.Notice("Media Backlog Tracker: cover cache cleared.");
				})
			);

		// --- Syntax reference ---
		containerEl.createEl("h3", { text: "Checklist syntax" });
		const list = containerEl.createEl("ul");
		list.createEl("li", { text: "- [ ] Dune (2021) #movie" });
		list.createEl("li", { text: "- [x] The Bear (2022) #tv" });
		list.createEl("li", { text: "- [ ] Project Hail Mary #book" });
		list.createEl("li", { text: "- [ ] Baldur's Gate 3 (2023) #game" });
		containerEl.createEl("p", {
			text: "Wrap the checklist in a ```media-tracker code block, or just use the + tile at the end of the rendered row to add items through a form instead.",
			cls: "setting-item-description",
		});
	}
}

/* ---------------- add-item modal ---------------- */

const TYPE_OPTIONS = [
	{ value: "movie", label: "Movie" },
	{ value: "tv", label: "TV" },
	{ value: "book", label: "Book" },
	{ value: "game", label: "Game" },
];

class AddItemModal extends obsidian.Modal {
	constructor(app, onSubmit) {
		super(app);
		this.onSubmit = onSubmit;
		this.type = "movie";
		this.titleValue = "";
		this.yearValue = "";
	}

	onOpen() {
		const { contentEl } = this;
		contentEl.empty();
		contentEl.createEl("h2", { text: "Add to backlog" });

		let titleInputEl;
		new obsidian.Setting(contentEl).setName("Title").addText((text) => {
			text.setPlaceholder("e.g. Dune").onChange((v) => (this.titleValue = v));
			titleInputEl = text.inputEl;
		});

		new obsidian.Setting(contentEl)
			.setName("Year")
			.setDesc("Optional — improves match accuracy for movies & games.")
			.addText((text) => {
				text.setPlaceholder("e.g. 2021").onChange((v) => (this.yearValue = v));
			});

		const typeSetting = new obsidian.Setting(contentEl).setName("Type");
		const radioGroup = typeSetting.controlEl.createDiv({ cls: "mbt-radio-group" });
		for (const opt of TYPE_OPTIONS) {
			const label = radioGroup.createEl("label", { cls: "mbt-radio-option" });
			const radio = label.createEl("input", {
				attr: { type: "radio", name: "mbt-add-type", value: opt.value },
			});
			if (opt.value === this.type) radio.checked = true;
			radio.addEventListener("change", () => {
				if (radio.checked) this.type = opt.value;
			});
			label.createSpan({ text: opt.label });
		}

		new obsidian.Setting(contentEl).addButton((btn) =>
			btn
				.setButtonText("Add")
				.setCta()
				.onClick(() => this.submit())
		);

		setTimeout(() => titleInputEl && titleInputEl.focus(), 0);
	}

	submit() {
		const title = this.titleValue.trim();
		if (!title) {
			new obsidian.Notice("Title is required.");
			return;
		}
		this.onSubmit({ title, year: this.yearValue.trim(), type: this.type });
		this.close();
	}

	onClose() {
		this.contentEl.empty();
	}
}

/* ---------------- main plugin ---------------- */

class MediaBacklogTrackerPlugin extends obsidian.Plugin {
	async onload() {
		await this.loadSettings();
		this.addSettingTab(new MediaTrackerSettingTab(this.app, this));
		this.registerMarkdownCodeBlockProcessor("media-tracker", (source, el, ctx) => {
			this.renderGrid(source, el, ctx);
		});
	}

	async loadSettings() {
		this.settings = Object.assign({}, DEFAULT_SETTINGS, await this.loadData());
	}

	async saveSettings() {
		await this.saveData(this.settings);
	}

	cacheKey(item) {
		return `${item.type}:${item.title.toLowerCase()}:${item.year || ""}`;
	}

	renderGrid(source, el, ctx) {
		const items = parseMediaList(source);
		const container = el.createDiv({ cls: "mbt-container" });
		const grid = container.createDiv({ cls: "mbt-grid" });
		grid.addEventListener(
			"wheel",
			(e) => {
				if (Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return;
				grid.scrollLeft += e.deltaY * WHEEL_SCROLL_MULTIPLIER;
				e.preventDefault();
			},
			{ passive: false }
		);

		if (items.length === 0) {
			container.createDiv({
				cls: "mbt-empty",
				text: "No items yet. Use the + tile below, or write: - [ ] Title (Year) #movie / #tv / #book / #game",
			});
		}

		for (const item of items) {
			const card = grid.createDiv({ cls: "mbt-card" + (item.done ? " mbt-done" : "") });
			const coverWrap = card.createDiv({ cls: "mbt-cover-wrap" });
			const placeholder = coverWrap.createDiv({ cls: "mbt-cover-placeholder" });

			const meta = card.createDiv({ cls: "mbt-meta" });
			meta.createDiv({ cls: "mbt-title", text: item.title });
			if (item.year) meta.createDiv({ cls: "mbt-year", text: item.year });

			this.setCover(item, coverWrap, placeholder);

			card.addEventListener("contextmenu", (e) => {
				e.preventDefault();
				const menu = new obsidian.Menu();
				menu.addItem((menuItem) =>
					menuItem
						.setTitle("Delete")
						.setIcon("trash")
						.onClick(() => this.deleteItem(ctx, el, item))
				);
				menu.showAtMouseEvent(e);
			});
		}

		const addCard = grid.createDiv({ cls: "mbt-add-card" });
		addCard.createDiv({ cls: "mbt-add-icon", text: "+" });
		addCard.createDiv({ cls: "mbt-add-label", text: "Add" });
		addCard.addEventListener("click", () => {
			new AddItemModal(this.app, (input) => this.appendItem(ctx, el, input)).open();
		});
	}

	async setCover(item, coverWrap, placeholder) {
		const key = this.cacheKey(item);
		const cached = this.settings.coverCache[key];

		const applyImage = (url) => {
			const img = coverWrap.createEl("img", { cls: "mbt-cover-img" });
			img.src = url;
			img.loading = "lazy";
			img.alt = item.title;
			placeholder.remove();
		};

		if (cached) {
			applyImage(cached);
			return;
		}
		if (cached === null) {
			return;
		}

		const resolved = await resolveCover(item, {
			tmdbApiKey: this.settings.tmdbApiKey,
			steamGridDbApiKey: this.settings.steamGridDbApiKey,
		});

		this.settings.coverCache[key] = resolved;
		await this.saveSettings();

		if (resolved) applyImage(resolved);
	}

	/** Appends a new checklist line to the actual markdown source backing this code block. */
	async appendItem(ctx, el, input) {
		const file = this.app.vault.getAbstractFileByPath(ctx.sourcePath);
		if (!file || !(file instanceof obsidian.TFile)) return;

		const info = ctx.getSectionInfo(el);
		if (!info) return;

		const yearPart = input.year ? ` (${input.year})` : "";
		const newLine = `- [ ] ${input.title}${yearPart} #${input.type}`;

		const content = await this.app.vault.read(file);
		const lines = content.split("\n");
		lines.splice(info.lineEnd, 0, newLine);
		await this.app.vault.modify(file, lines.join("\n"));
	}

	/** Removes this item's exact source line from the file. */
	async deleteItem(ctx, el, item) {
		const file = this.app.vault.getAbstractFileByPath(ctx.sourcePath);
		if (!file || !(file instanceof obsidian.TFile)) return;

		const info = ctx.getSectionInfo(el);
		if (!info) return;

		const content = await this.app.vault.read(file);
		const lines = content.split("\n");
		for (let i = info.lineStart; i <= info.lineEnd; i++) {
			if (lines[i] === item.raw) {
				lines.splice(i, 1);
				break;
			}
		}
		await this.app.vault.modify(file, lines.join("\n"));
	}
}

module.exports = MediaBacklogTrackerPlugin;
