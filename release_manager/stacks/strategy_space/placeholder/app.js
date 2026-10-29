(function () {
  "use strict";

  var STORAGE_KEY = "strategyspace.clock.hour12";

  var WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
  var MONTHS = ["January", "February", "March", "April", "May", "June",
                "July", "August", "September", "October", "November", "December"];

  var readout = document.getElementById("readout");
  var spoken = document.getElementById("spoken");
  var hours = document.getElementById("hours");
  var minutes = document.getElementById("minutes");
  var seconds = document.getElementById("seconds");
  var meridiem = document.getElementById("meridiem");
  var weekday = document.getElementById("weekday");
  var datestamp = document.getElementById("datestamp");
  var opt24 = document.getElementById("opt-24");
  var opt12 = document.getElementById("opt-12");

  if (!readout || !spoken || !hours || !minutes || !seconds || !meridiem ||
      !weekday || !datestamp || !opt24 || !opt12) {
    return;
  }

  var hour12 = storedPreference();

  function store() {
    try {
      return window.localStorage;
    } catch (error) {
      return null;
    }
  }

  function storedPreference() {
    var box = store();
    return box !== null && box.getItem(STORAGE_KEY) === "true";
  }

  function remember() {
    var box = store();
    if (box === null) {
      return;
    }
    try {
      box.setItem(STORAGE_KEY, hour12 ? "true" : "false");
    } catch (error) {
      return;
    }
  }

  function pad(value) {
    return value < 10 ? "0" + value : String(value);
  }

  function render() {
    var now = new Date();
    var hour = now.getHours();
    var shown = hour12 ? (hour % 12 || 12) : hour;

    hours.textContent = hour12 ? String(shown) : pad(shown);
    minutes.textContent = pad(now.getMinutes());
    seconds.textContent = pad(now.getSeconds());
    meridiem.textContent = hour12 ? (hour < 12 ? "AM" : "PM") : "";

    weekday.textContent = WEEKDAYS[now.getDay()];
    datestamp.textContent = pad(now.getDate()) + " " + MONTHS[now.getMonth()] + " " + now.getFullYear();

    readout.setAttribute("datetime",
      now.getFullYear() + "-" + pad(now.getMonth() + 1) + "-" + pad(now.getDate()) +
      "T" + pad(hour) + ":" + pad(now.getMinutes()) + ":" + pad(now.getSeconds()));

    spoken.textContent = shown + ":" + pad(now.getMinutes()) + ":" + pad(now.getSeconds()) +
      (hour12 ? " " + meridiem.textContent : "");
  }

  function setFormat(next) {
    hour12 = next;
    opt12.setAttribute("aria-pressed", hour12 ? "true" : "false");
    opt24.setAttribute("aria-pressed", hour12 ? "false" : "true");
    remember();
    render();
  }

  function tick() {
    render();
    window.setTimeout(tick, 1000 - (Date.now() % 1000));
  }

  opt24.addEventListener("click", function () { setFormat(false); });
  opt12.addEventListener("click", function () { setFormat(true); });

  setFormat(hour12);
  tick();
})();
