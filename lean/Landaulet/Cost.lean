module

public import Landaulet.Order

/-!
# Costs: sums of terms with coefficients

What `crates/core/src/cost.rs` makes of costs has the value it should, and `Cost::order` is the order.
-/

@[expose] public section

namespace Landaulet

open Finset

variable {ι : Type*} [Fintype ι]

/-- The value of a cost: `Cost::eval` in Rust. -/
noncomputable def cost (terms : Finset (Monomial ι)) (by_ : Monomial ι → ℝ) (sizes : ι → ℝ) : ℝ :=
  ∑ term ∈ terms, by_ term * term.eval sizes

/-- `Cost::order` in Rust: of the terms that add to the cost, and a constant. -/
noncomputable def orderOf (terms : Finset (Monomial ι)) (by_ : Monomial ι → ℝ) :
    Finset (Monomial ι) := by
  classical exact reduced (insert 0 (terms.filter fun term => 0 < by_ term))

section Order

variable [LinearOrder ι]

/-- **A cost is `O` of its order**, whatever it takes off. -/
theorem cost_within_order (terms : Finset (Monomial ι)) (by_ : Monomial ι → ℝ) :
    Within (cost terms by_) (total (orderOf terms by_)) := by
  classical
  refine Within.trans (g := total (insert 0 (terms.filter fun term => 0 < by_ term))) ?_
    (reduced_is_the_order _).1
  refine ⟨∑ term ∈ terms, |by_ term|, sum_nonneg fun _ _ => abs_nonneg _, ?_⟩
  refine (Large.at_least 2).mono fun sizes big => ?_
  rw [cost, sum_mul]
  refine sum_le_sum fun term found => ?_
  have value := (term.eval_pos big).le
  have whole := total_nonneg (insert 0 (terms.filter fun term => 0 < by_ term)) big
  rcases le_or_gt (by_ term) 0 with off | on
  · exact (mul_nonpos_of_nonpos_of_nonneg off value).trans (mul_nonneg (abs_nonneg _) whole)
  · exact mul_le_mul (le_abs_self _)
      (eval_le_total (mem_insert_of_mem (mem_filter.2 ⟨found, on⟩)) big) value (abs_nonneg _)

/-- **The order says no more than the cost**, but for a constant, if the cost takes nothing off. -/
theorem order_within_cost (terms : Finset (Monomial ι)) (by_ : Monomial ι → ℝ)
    (adds : ∀ term ∈ terms, 0 < by_ term) :
    Within (total (orderOf terms by_)) fun sizes => cost terms by_ sizes + 1 := by
  classical
  refine Within.trans (reduced_is_the_order _).2 ?_
  refine ⟨1 + ∑ term ∈ terms, 1 / by_ term,
    add_nonneg zero_le_one (sum_nonneg fun term found => (one_div_pos.2 (adds term found)).le), ?_⟩
  refine (Large.at_least 2).mono fun sizes big => ?_
  have parts : ∀ term ∈ terms, 0 ≤ by_ term * term.eval sizes := fun term found =>
    mul_nonneg (adds term found).le (term.eval_pos big).le
  have whole : 0 ≤ cost terms by_ sizes := sum_nonneg parts
  have each : ∀ term ∈ terms, term.eval sizes ≤ 1 / by_ term * (cost terms by_ sizes + 1) :=
    fun term found => by
      have part : by_ term * term.eval sizes ≤ cost terms by_ sizes := single_le_sum parts found
      rw [one_div, inv_mul_eq_div, le_div_iff₀ (adds term found)]
      linarith
  have most : total (insert 0 (terms.filter fun term => 0 < by_ term)) sizes ≤
      1 + ∑ term ∈ terms, term.eval sizes := by
    rw [filter_true_of_mem adds]
    by_cases found : (0 : Monomial ι) ∈ terms
    · rw [insert_eq_of_mem found, total]
      linarith
    · rw [total, sum_insert found, Monomial.eval_zero]
  have sum := sum_le_sum each
  rw [← sum_mul] at sum
  nlinarith

end Order

/-- `Cost::plus` in Rust. -/
theorem cost_add (terms : Finset (Monomial ι)) (a b : Monomial ι → ℝ) (sizes : ι → ℝ) :
    cost terms (a + b) sizes = cost terms a sizes + cost terms b sizes := by
  simp [cost, add_mul, sum_add_distrib]

/-- `Cost::times` in Rust: every term of one with every term of the other. -/
theorem cost_mul (terms others : Finset (Monomial ι)) (a b : Monomial ι → ℝ) (sizes : ι → ℝ) :
    cost terms a sizes * cost others b sizes =
      ∑ left ∈ terms, ∑ right ∈ others, a left * b right * (left + right).eval sizes := by
  simp only [cost, sum_mul_sum, Monomial.eval_add]
  exact sum_congr rfl fun _ _ => sum_congr rfl fun _ _ => by ring

/-- `Cost::sqrt` in Rust: half of each power, where that is whole. -/
theorem sqrt_term {by_ : ℝ} (nonneg : 0 ≤ by_) (half : Monomial ι) {sizes : ι → ℝ}
    (large : ∀ i, 2 ≤ sizes i) :
    √(by_ * (half + half).eval sizes) = √by_ * half.eval sizes := by
  rw [Real.sqrt_mul nonneg, Monomial.eval_add, Real.sqrt_mul_self (half.eval_pos large).le]

/-- `Cost::log2` in Rust: a sum over the sizes, for a term without logarithms. -/
theorem log2_term {by_ : ℝ} (positive : 0 < by_) (term : Monomial ι)
    (plain : ∀ i, (term i).logs = 0) {sizes : ι → ℝ} (large : ∀ i, 2 ≤ sizes i) :
    Real.logb 2 (by_ * term.eval sizes) =
      Real.logb 2 by_ +
        ∑ i, (((term i).exp : ℝ) / (expScale : ℝ) * sizes i +
          ((term i).halves : ℝ) / 2 * Real.logb 2 (sizes i)) := by
  rw [Real.logb_mul positive.ne' (term.eval_pos large).ne', Monomial.eval,
    Real.logb_prod _ _ fun i _ => (Power.eval_pos (term i) (large i)).ne']
  congr 1
  refine sum_congr rfl fun i _ => ?_
  have root_pos : 0 < √(sizes i) := Real.sqrt_pos.2 (by linarith [large i])
  rw [Power.eval, plain i, pow_zero, mul_one,
    Real.logb_mul (pow_pos (Power.step_pos _) _).ne' (pow_pos root_pos _).ne',
    Real.logb_pow, Real.logb_pow, Power.step,
    Real.logb_rpow zero_lt_two one_lt_two.ne',
    Real.logb, Real.logb, Real.log_sqrt (by linarith [large i])]
  ring

/-- `Cost::substitute` in Rust: what a power is made of when its size becomes a cost. -/
theorem power_of_cost (power : Power) {size : ℝ} (nonneg : 0 ≤ size) :
    power.eval size =
      Power.step size ^ power.exp *
        size ^ (power.halves / 2) * (if power.halves % 2 = 1 then √size else 1) *
        Real.logb 2 size ^ power.logs := by
  have halves := Nat.div_add_mod power.halves 2
  have whole : √size ^ power.halves =
      size ^ (power.halves / 2) * √size ^ (power.halves % 2) := by
    conv_lhs => rw [← halves, pow_add, pow_mul, Real.sq_sqrt nonneg]
  rw [Power.eval, whole]
  rcases Nat.mod_two_eq_zero_or_one power.halves with even | odd
  · simp [even, mul_assoc]
  · simp [odd, mul_assoc]

end Landaulet
