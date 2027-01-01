const d=new Date(Date.UTC(2021,4,6)); console.log(d.getYear(), d.toGMTString()); d.setYear(98); console.log(d.toISOString()); d.setYear(2005); console.log(d.toISOString());
