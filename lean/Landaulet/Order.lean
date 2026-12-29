module

public import Landaulet.Growth

/-!
# What `Order` in `crates/core/src/order.rs` says is so

An order is the set of terms that are left of a sum when those that the others outgrow are taken out.
`Order::is_within` compares two of them, by whether each term of one is covered by a weighted mean
of the terms of the other.
-/

@[expose] public section

namespace Landaulet

open Finset

variable {ι : Type*} [Fintype ι]

/-- A sum of terms, each once. -/
noncomputable def total (terms : Finset (Monomial ι)) (sizes : ι → ℝ) : ℝ :=
  ∑ term ∈ terms, term.eval sizes

/-- `f` is in the end at most some multiple of `g`: `f = O(g)`. -/
def Within (f g : (ι → ℝ) → ℝ) : Prop :=
  ∃ times : ℝ, 0 ≤ times ∧ Large fun sizes => f sizes ≤ times * g sizes

omit [Fintype ι] in
theorem Within.trans {f g h : (ι → ℝ) → ℝ} (one : Within f g) (other : Within g h) : Within f h :=
  let ⟨a, a_nonneg, below⟩ := one
  let ⟨b, b_nonneg, above⟩ := other
  ⟨a * b, mul_nonneg a_nonneg b_nonneg, (below.and above).mono fun sizes both =>
    both.1.trans (by rw [mul_assoc]; exact mul_le_mul_of_nonneg_left both.2 a_nonneg)⟩

/-- Some weighted mean of `terms` has at least the powers of `term`: `Monomial::is_within_sum` and
`covers` in Rust. -/
def Covers (terms : Finset (Monomial ι)) (term : Monomial ι) : Prop :=
  ∃ weights : Monomial ι → ℕ,
    0 < ∑ u ∈ terms, weights u ∧
    (∑ u ∈ terms, weights u) • term ≤ ∑ u ∈ terms, weights u • u

/-- Evaluating a weighted sum of monomials is the product of their powers. -/
theorem eval_sum_nsmul (terms : Finset (Monomial ι)) (weights : Monomial ι → ℕ) (sizes : ι → ℝ) :
    (∑ u ∈ terms, weights u • u).eval sizes = ∏ u ∈ terms, u.eval sizes ^ weights u := by
  classical
  induction terms using Finset.induction_on with
  | empty => simp [Monomial.eval_zero]
  | insert u rest not_in ih =>
    rw [sum_insert not_in, prod_insert not_in, Monomial.eval_add, Monomial.eval_nsmul, ih]

/-- What a weighted mean says of the values. -/
theorem covers_eval {terms : Finset (Monomial ι)} {term : Monomial ι} {weights : Monomial ι → ℕ}
    (most : (∑ u ∈ terms, weights u) • term ≤ ∑ u ∈ terms, weights u • u) :
    Large fun sizes =>
      term.eval sizes ^ (∑ u ∈ terms, weights u) ≤ ∏ u ∈ terms, u.eval sizes ^ weights u :=
  (Monomial.eval_le most).mono fun sizes below => by
    simpa only [Monomial.eval_nsmul, eval_sum_nsmul] using below

theorem eval_le_total {terms : Finset (Monomial ι)} {term : Monomial ι} (found : term ∈ terms)
    {sizes : ι → ℝ} (large : ∀ i, 2 ≤ sizes i) : term.eval sizes ≤ total terms sizes :=
  single_le_sum (f := fun term : Monomial ι => term.eval sizes)
    (fun term _ => (term.eval_pos large).le) found

theorem total_nonneg (terms : Finset (Monomial ι)) {sizes : ι → ℝ} (large : ∀ i, 2 ≤ sizes i) :
    0 ≤ total terms sizes :=
  sum_nonneg fun term _ => (term.eval_pos large).le

/-- A term covered by a weighted mean of `terms` is in the end at most their sum. -/
theorem covers_le_total {terms : Finset (Monomial ι)} {term : Monomial ι}
    (covered : Covers terms term) :
    Large fun sizes => term.eval sizes ≤ total terms sizes := by
  obtain ⟨weights, some, most⟩ := covered
  refine ((covers_eval most).and (Large.at_least 2)).mono fun sizes both => ?_
  have nonneg : 0 ≤ total terms sizes := total_nonneg terms both.2
  refine le_of_pow_le_pow_left₀ some.ne' nonneg (both.1.trans ?_)
  calc ∏ u ∈ terms, u.eval sizes ^ weights u
      ≤ ∏ u ∈ terms, total terms sizes ^ weights u := by
        gcongr with u u_in
        · exact fun u _ => pow_nonneg (u.eval_pos both.2).le _
        · exact (u.eval_pos both.2).le
        · exact eval_le_total u_in both.2
    _ = total terms sizes ^ ∑ u ∈ terms, weights u := by rw [prod_pow_eq_pow_sum]

/-- **`Order::is_within` is right when it says yes**: if each term of one order is covered by the
other, the one is `O` of the other. -/
theorem is_within_is_right {order bound : Finset (Monomial ι)}
    (each : ∀ term ∈ order, Covers bound term) : Within (total order) (total bound) := by
  refine ⟨#order, Nat.cast_nonneg _, ?_⟩
  have all : Large fun sizes => ∀ term ∈ order, term.eval sizes ≤ total bound sizes :=
    Large.all order fun term found => covers_le_total (each term found)
  exact all.mono fun sizes below => by
    simpa [total, nsmul_eq_mul] using sum_le_card_nsmul order _ _ below

/-- **With one size, `Order::is_within` is right when it says no, too.** -/
theorem is_within_finds_all [Unique ι] {order bound : Finset (Monomial ι)}
    (within : Within (total order) (total bound)) : ∀ term ∈ order, Covers bound term := by
  classical
  intro term found
  by_contra uncovered
  have less : ∀ other ∈ bound, other default < term default := fun other other_in => by
    by_contra most
    refine uncovered ⟨fun u => if u = other then 1 else 0, ?_, fun i => ?_⟩
    · simp [other_in]
    · rw [Unique.eq_default i]
      have hsum : (∑ u ∈ bound, (if u = other then 1 else 0) • u) = other := by
        simp [other_in]
      have hweight : (∑ u ∈ bound, if u = other then 1 else 0) = 1 := by
        simp [other_in]
      rw [hweight, one_nsmul, hsum]
      exact not_lt.1 most
  obtain ⟨times, nonneg, large⟩ := within
  set share : ℝ := 1 / (2 * (times * #bound + 1)) with share_def
  have room : 0 < 2 * (times * #bound + 1) := by positivity
  have small : ∀ other ∈ bound, Large fun sizes : ι → ℝ =>
      other.eval sizes ≤ share * term.eval sizes := fun other other_in =>
    (Large.of_size default (Power.eval_lt (less other other_in) (one_div_pos.2 room))).mono
      fun sizes below => by simpa only [Monomial.eval, Fintype.prod_unique] using below
  obtain ⟨least, all⟩ := (large.and (Large.all bound small)).and (Large.at_least 2)
  obtain ⟨⟨below, each⟩, big⟩ := all (fun _ => max least 2) fun _ => le_max_left _ _
  set sizes : ι → ℝ := fun _ => max least 2
  have value : 0 < term.eval sizes := term.eval_pos big
  have sum : total bound sizes ≤ #bound * (share * term.eval sizes) := by
    simpa [total, nsmul_eq_mul] using sum_le_card_nsmul bound _ _ each
  have most : term.eval sizes ≤ times * (#bound * (share * term.eval sizes)) :=
    (eval_le_total found big).trans (below.trans (mul_le_mul_of_nonneg_left sum nonneg))
  have half : times * (#bound * share) < 1 := by
    rw [share_def, ← mul_assoc, mul_one_div, div_lt_one room]
    nlinarith [mul_nonneg nonneg (Nat.cast_nonneg (α := ℝ) #bound)]
  nlinarith

/-- What is left of the terms without those that the others outgrow: `Order::from_iter` in Rust. -/
noncomputable def reduced (terms : Finset (Monomial ι)) : Finset (Monomial ι) := by
  classical exact terms.filter fun term => ¬ Covers (terms.erase term) term

theorem mem_reduced {terms : Finset (Monomial ι)} {term : Monomial ι} :
    term ∈ reduced terms ↔ term ∈ terms ∧ ¬ Covers (terms.erase term) term := by
  classical simp [reduced]

theorem reduced_subset (terms : Finset (Monomial ι)) : reduced terms ⊆ terms :=
  fun _ found => (mem_reduced.1 found).1

section Reduced

/-- A weighted product of positive numbers bounded by `most` is strictly smaller than `most` to the
total weight if any factor with positive weight is strictly smaller. -/
theorem prod_pow_lt_pow_sum {s : Finset (Monomial ι)} {f : Monomial ι → ℝ} {w : Monomial ι → ℕ}
    {most : ℝ} (pos : ∀ u ∈ s, 0 < f u) (le : ∀ u ∈ s, f u ≤ most)
    {u₀ : Monomial ι} (u₀_in : u₀ ∈ s) (w_pos : w u₀ ≠ 0) (less : f u₀ < most) :
    ∏ u ∈ s, f u ^ w u < most ^ ∑ u ∈ s, w u := by
  classical
  have most_pos : 0 < most := (pos u₀ u₀_in).trans less
  rw [← mul_prod_erase s _ u₀_in, ← add_sum_erase s _ u₀_in, pow_add, ← prod_pow_eq_pow_sum]
  have hhead : f u₀ ^ w u₀ < most ^ w u₀ :=
    pow_lt_pow_left₀ less (pos u₀ u₀_in).le w_pos
  have htail : ∏ u ∈ s.erase u₀, f u ^ w u ≤ ∏ u ∈ s.erase u₀, most ^ w u := by
    gcongr with u u_in
    · exact fun u u_in => pow_nonneg (pos u (mem_of_mem_erase u_in)).le _
    · exact (pos u (mem_of_mem_erase u_in)).le
    · exact le u (mem_of_mem_erase u_in)
  have htail_pos : 0 < ∏ u ∈ s.erase u₀, most ^ w u :=
    prod_pos fun u _ => pow_pos most_pos _
  calc f u₀ ^ w u₀ * ∏ u ∈ s.erase u₀, f u ^ w u
      ≤ f u₀ ^ w u₀ * ∏ u ∈ s.erase u₀, most ^ w u :=
        mul_le_mul_of_nonneg_left htail (pow_pos (pos u₀ u₀_in) _).le
    _ < most ^ w u₀ * ∏ u ∈ s.erase u₀, most ^ w u :=
        mul_lt_mul_of_pos_right hhead htail_pos

/-- `toLex` commutes with weighted sums of monomials. -/
theorem toLex_sum_nsmul (s : Finset (Monomial ι)) (w : Monomial ι → ℕ) :
    toLex (∑ u ∈ s, w u • u) = ∑ u ∈ s, w u • toLex u := by
  classical
  induction s using Finset.induction_on with
  | empty => rfl
  | insert u rest not_in ih =>
    rw [sum_insert not_in, sum_insert not_in]
    exact congrArg (w u • toLex u + ·) ih

variable [LinearOrder ι]

/-- A weighted sum of strictly smaller monomials in lexicographic order is strictly smaller than the
total weight times the bound. -/
theorem sum_nsmul_lt_sum_nsmul
    {s : Finset (Monomial ι)} {w : Monomial ι → ℕ} {bound : Lex (ι → Power)}
    (some : 0 < ∑ u ∈ s, w u) (less : ∀ u ∈ s, w u ≠ 0 → toLex u < bound) :
    ∑ u ∈ s, w u • toLex u < (∑ u ∈ s, w u) • bound := by
  classical
  induction s using Finset.induction_on with
  | empty => simp at some
  | insert u rest not_in ih =>
    rw [sum_insert not_in, sum_insert not_in, add_nsmul]
    rcases Nat.eq_zero_or_pos (w u) with hwu | hwu
    · rw [hwu, zero_nsmul, zero_nsmul, zero_add, zero_add]
      have rest_pos : 0 < ∑ v ∈ rest, w v := by
        rw [sum_insert not_in, hwu, zero_add] at some
        exact some
      exact ih rest_pos fun v v_in hwv => less v (mem_insert_of_mem v_in) hwv
    · have hhead : w u • toLex u < w u • bound :=
        nsmul_lt_nsmul_right hwu.ne' (less u (mem_insert_self u rest) hwu.ne')
      rcases Nat.eq_zero_or_pos (∑ v ∈ rest, w v) with hrest | hrest
      · have all_zero : ∀ v ∈ rest, w v = 0 := sum_eq_zero_iff.1 hrest
        have hsum_zero : ∑ v ∈ rest, w v • toLex v = 0 :=
          sum_eq_zero fun v v_in => by rw [all_zero v v_in, zero_nsmul]
        rw [hrest, zero_nsmul, add_zero, hsum_zero, add_zero]
        exact hhead
      · exact add_lt_add hhead (ih hrest fun v v_in hwv => less v (mem_insert_of_mem v_in) hwv)

/-- Wherever the sizes are large enough, a term that is left is as large as any. Terms can outgrow
each other in a circle only where they are equally large, and then the last of them in any order that
goes with adding powers is left. -/
theorem reduced_has_largest (terms : Finset (Monomial ι)) :
    Large fun sizes => ∀ term ∈ terms, ∃ left ∈ reduced terms, term.eval sizes ≤ left.eval sizes := by
  classical
  have means : ∀ term ∈ terms, Large fun sizes : ι → ℝ =>
      Covers (terms.erase term) term →
        ∃ weights : Monomial ι → ℕ,
          0 < ∑ u ∈ terms.erase term, weights u ∧
          (∑ u ∈ terms.erase term, weights u) • term ≤ ∑ u ∈ terms.erase term, weights u • u ∧
          term.eval sizes ^ (∑ u ∈ terms.erase term, weights u) ≤
            ∏ u ∈ terms.erase term, u.eval sizes ^ weights u := by
    intro term _
    by_cases covered : Covers (terms.erase term) term
    · obtain ⟨weights, some, most⟩ := covered
      exact (covers_eval most).mono fun sizes below _ => ⟨weights, some, most, below⟩
    · exact ⟨0, fun _ _ covers => absurd covers covered⟩
  refine ((Large.all terms means).and (Large.at_least 2)).mono fun sizes both term found => ?_
  obtain ⟨each, big⟩ := both
  obtain ⟨top, top_in, highest⟩ :=
    exists_max_image terms (fun term : Monomial ι => term.eval sizes) ⟨term, found⟩
  obtain ⟨last, last_in, latest⟩ :=
    exists_max_image (terms.filter fun term => term.eval sizes = top.eval sizes) toLex
      ⟨top, mem_filter.2 ⟨top_in, rfl⟩⟩
  obtain ⟨last_in, same⟩ := mem_filter.1 last_in
  refine ⟨last, mem_reduced.2 ⟨last_in, fun covered => ?_⟩, same ▸ highest term found⟩
  obtain ⟨weights, some, most, below⟩ := each last last_in covered
  have pos : ∀ u ∈ terms.erase last, 0 < u.eval sizes := fun u _ => u.eval_pos big
  have le : ∀ u ∈ terms.erase last, u.eval sizes ≤ last.eval sizes :=
    fun u u_in => same ▸ highest u (mem_of_mem_erase u_in)
  have before : ∀ u ∈ terms.erase last, u.eval sizes = last.eval sizes →
      toLex u < toLex last := fun u u_in equal =>
    lt_of_le_of_ne (latest _ (mem_filter.2 ⟨mem_of_mem_erase u_in, equal.trans same⟩))
      fun eq => ne_of_mem_erase u_in (toLex_inj.1 eq)
  have each_before : ∀ u ∈ terms.erase last, weights u ≠ 0 → toLex u < toLex last :=
    fun u u_in hw => before u u_in <| by
      by_contra differs
      exact below.not_gt
        (prod_pow_lt_pow_sum pos le u_in hw ((le u u_in).lt_of_ne differs))
  have lex : (∑ u ∈ terms.erase last, weights u) • toLex last ≤
      ∑ u ∈ terms.erase last, weights u • toLex u := by
    rw [← toLex_sum_nsmul]
    exact Pi.toLex_monotone most
  exact lex.not_gt (sum_nsmul_lt_sum_nsmul some each_before)

/-- **Taking out what the others outgrow changes no order**: the terms together are `O` of those that
are left, which are among them. -/
theorem reduced_is_the_order (terms : Finset (Monomial ι)) :
    Within (total terms) (total (reduced terms)) ∧ Within (total (reduced terms)) (total terms) := by
  constructor
  · refine ⟨#terms, Nat.cast_nonneg _, ?_⟩
    refine ((reduced_has_largest terms).and (Large.at_least 2)).mono fun sizes both => ?_
    have each : ∀ term ∈ terms, term.eval sizes ≤ total (reduced terms) sizes :=
      fun term found =>
        let ⟨_, left_in, below⟩ := both.1 term found
        below.trans (eval_le_total left_in both.2)
    simpa [total, nsmul_eq_mul] using sum_le_card_nsmul terms _ _ each
  · exact ⟨1, zero_le_one, (Large.at_least 2).mono fun sizes big => by
      rw [one_mul]
      exact sum_le_sum_of_subset_of_nonneg (reduced_subset terms) fun term _ _ =>
        (term.eval_pos big).le⟩

end Reduced

end Landaulet
