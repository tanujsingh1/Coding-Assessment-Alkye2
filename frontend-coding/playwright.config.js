export default {
  webServer: {
    command: "npm run dev -- --port 5179 --strictPort",
    url: "http://localhost:5179",
  },
  use: {
    baseURL: "http://localhost:5179",
    channel: process.env.CHROME_CHANNEL,
  },
};
