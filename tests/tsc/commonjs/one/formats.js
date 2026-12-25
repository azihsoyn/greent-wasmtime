module.exports = {
  'default': 'second',
  formatters: {
    first: function (value) { return value + "1"; },
    second: function (value) { return value + "2"; }
  }
};
