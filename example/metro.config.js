const { getDefaultConfig } = require('expo/metro-config');
const { getBundleModeMetroConfig } = require('react-native-worklets/bundleMode');

const config = getDefaultConfig(__dirname);
config.resolver.assetExts.push('gnmpack', 'splat');

// Last, because it wraps the settings above.
module.exports = getBundleModeMetroConfig(config);
