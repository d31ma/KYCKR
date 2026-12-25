class PriceUtils
  def self.with_tax(cents)
    _require_positive(cents)
    (cents * 1.2).round
  end

  def self._require_positive(cents)
    raise ArgumentError, "A price is never negative." if cents.negative?
  end
end
