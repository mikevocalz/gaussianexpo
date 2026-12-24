require "json"

package = JSON.parse(File.read(File.join(__dir__, "package.json")))

Pod::Spec.new do |s|
  s.name = "GaussianExpo"
  s.version = package["version"]
  s.summary = package["description"]
  s.homepage = package["repository"]["url"]
  s.license = package["license"]
  s.author = "Mike Allen"
  s.platforms = { :ios => "15.1" }
  s.source = { :git => "https://github.com/mikevocalz/gaussianexpo.git", :tag => s.version.to_s }
  s.swift_version = "5.9"
  s.source_files = ["ios/**/*.{swift,h,m,mm}"]
  s.dependency "NitroModules"
  load "nitrogen/generated/ios/GaussianExpo+autolinking.rb"
  add_nitrogen_files(s)
end
