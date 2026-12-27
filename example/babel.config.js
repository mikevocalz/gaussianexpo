module.exports = (api) => {
  api.cache(true);
  return {
    // The preset would add the Worklets plugin a second time, without Bundle Mode.
    presets: [['babel-preset-expo', { worklets: false, reanimated: false }]],
    plugins: [['react-native-worklets/plugin', { bundleMode: true }]],
  };
};
