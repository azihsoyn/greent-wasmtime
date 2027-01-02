console.log(Object.setPrototypeOf("a", null), Object.setPrototypeOf(5, {})); try { Object.setPrototypeOf(null, {}); } catch (e) { console.log(e.message); }
