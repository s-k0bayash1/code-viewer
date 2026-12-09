require_relative 'lib/greeter'

def run(names, greeting: "Hello")
  greeter = Greeter.new(greeting)
  names.each_with_index do |name, index|
    puts "#{index}: #{greeter.greet(name)}"
  end
rescue StandardError => error
  warn error.message
end
