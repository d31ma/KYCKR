class PriceUtils
  def self.with_tax(cents)
    refuse_negative(cents)
    (cents * 1.2).round
  end

  private_class_method def self.refuse_negative(cents)
    raise ArgumentError, "A price is never negative." if cents.negative?
  end
end
