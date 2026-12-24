require 'json'

package = JSON.parse(File.read(File.join(__dir__, 'package.json')))

Pod::Spec.new do |s|
  s.name           = 'GaussianExpo'
  s.version        = package['version']
  s.summary        = package['description']
  s.description    = package['description']
  s.license        = package['license']
  s.author         = 'Mike Allen'
  s.homepage       = 'https://github.com/mikevocalz/gaussianexpo'
  s.source         = { :git => 'https://github.com/mikevocalz/gaussianexpo.git', :tag => s.version.to_s }
  s.platforms      = { :ios => '15.1' }
  s.swift_version  = '5.9'
  s.source_files   = 'ios/**/*.{h,m,mm,swift}'
  s.dependency 'ExpoModulesCore', '~> 59.0'
end
