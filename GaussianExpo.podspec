require "json"

package = JSON.parse(File.read(File.join(__dir__, "package.json")))

# Only here so that React Native's autolinking finds the package. Nitro v1 and this library
# build through Package.swift.
Pod::Spec.new do |s|
  s.name = "GaussianExpo"
  s.version = package["version"]
  s.summary = package["description"]
  s.homepage = package["homepage"]
  s.license = package["license"]
  s.authors = package["author"]
  s.source = { :git => "https://github.com/mikevocalz/gaussianexpo.git", :tag => "v#{s.version}" }
  s.ios.deployment_target = "16.0"
end
