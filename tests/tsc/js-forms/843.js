function ET() {} ET.prototype = Object.create(Object.prototype, { constructor: { value: ET } }); console.log(new ET().constructor === ET);
