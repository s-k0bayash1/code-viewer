class Greeter
  def initialize(greeting)
    @greeting = greeting
  end

  def greet(name)
    "#{@greeting}, #{name}!"
  end
end
