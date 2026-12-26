const { withProjectBuildGradle } = require('expo/config-plugins');

// react-native-nitro-modules 1.0.0-nightly.145 includes React Native headers that need these
// flags, but does not set them, so it fails on React Native 0.89 with "folly-config.h not
// found". The flags are React Native's own, from ReactAndroid/cmake-utils/folly-flags.cmake.
// Delete this plugin once a Nitro release sets them.
const FLAGS = [
  '-DFOLLY_NO_CONFIG=1',
  '-DFOLLY_HAVE_CLOCK_GETTIME=1',
  '-DFOLLY_USE_LIBCPP=1',
  '-DFOLLY_CFG_NO_COROUTINES=1',
  '-DFOLLY_MOBILE=1',
  '-DFOLLY_HAVE_RECVMMSG=1',
  '-DFOLLY_HAVE_PTHREAD=1',
  '-DFOLLY_HAVE_XSI_STRERROR_R=1',
];

const GRADLE = `
subprojects { subproject ->
  if (subproject.name == "react-native-nitro-modules") {
    subproject.plugins.withId("com.android.library") {
      subproject.android.defaultConfig.externalNativeBuild.cmake.cppFlags(${FLAGS.map((flag) => `"${flag}"`).join(', ')})
    }
  }
}
`;

module.exports = (config) =>
  withProjectBuildGradle(config, (gradle) => {
    if (!gradle.modResults.contents.includes(GRADLE)) gradle.modResults.contents += GRADLE;
    return gradle;
  });
