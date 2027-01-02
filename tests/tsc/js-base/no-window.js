function cwd() { const href = typeof window !== "undefined" && window.location?.href; if (href) { if (!href.startsWith("http")) return 1; return href; } return "x"; } console.log(cwd());
