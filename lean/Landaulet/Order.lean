module

public import Landaulet.Growth

/-!
# What `Order` in `crates/core/src/order.rs` says is so

An order is the set of terms that are left of a sum when those that the others outgrow are taken out.
`Order::is_within` compares two of them.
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

/-- Some mean of the two terms has at least the powers of the first: `Monomial::is_within_both` in
Rust. The mean is `part / (part + rest)` of `one`, and the rest of it `other`. -/
def Between (term one other : Monomial ι) : Prop :=
  ∃ part rest : ℕ, 0 < part + rest ∧ (part + rest) • term ≤ part • one + rest • other

/-- `covers` in Rust. -/
def Covers (terms : Finset (Monomial ι)) (term : Monomial ι) : Prop :=
  ∃ one ∈ terms, ∃ other ∈ terms, Between term one other

/-- What such a mean says of the values. -/
theorem between_eval {term one other : Monomial ι} {part rest : ℕ}
    (most : (part + rest) • term ≤ part • one + rest • other) :
    Large fun sizes =>
      term.eval sizes ^ (part + rest) ≤ one.eval sizes ^ part * other.eval sizes ^ rest :=
  (Monomial.eval_le most).mono fun sizes below => by
    simpa only [Monomial.eval_add, Monomial.eval_nsmul] using below

/-- A term between two others is in the end at most the larger of them. -/
theorem between_max {term one other : Monomial ι} (between : Between term one other) :
    Large fun sizes => term.eval sizes ≤ max (one.eval sizes) (other.eval sizes) := by
  obtain ⟨part, rest, some, most⟩ := between
  refine ((between_eval most).and (Large.at_least 2)).mono fun sizes both => ?_
  have pos := fun term : Monomial ι => term.eval_pos both.2
  have larger : 0 ≤ max (one.eval sizes) (other.eval sizes) := (pos one).le.trans (le_max_left _ _)
  refine le_of_pow_le_pow_left₀ some.ne' larger (both.1.trans ?_)
  rw [pow_add]
  exact mul_le_mul (pow_le_pow_left₀ (pos one).le (le_max_left _ _) _)
    (pow_le_pow_left₀ (pos other).le (le_max_right _ _) _) (pow_pos (pos other) _).le
    (pow_nonneg larger _)

theorem eval_le_total {terms : Finset (Monomial ι)} {term : Monomial ι} (found : term ∈ terms)
    {sizes : ι → ℝ} (large : ∀ i, 2 ≤ sizes i) : term.eval sizes ≤ total terms sizes :=
  single_le_sum (f := fun term : Monomial ι => term.eval sizes)
    (fun term _ => (term.eval_pos large).le) found

theorem total_nonneg (terms : Finset (Monomial ι)) {sizes : ι → ℝ} (large : ∀ i, 2 ≤ sizes i) :
    0 ≤ total terms sizes :=
  sum_nonneg fun term _ => (term.eval_pos large).le

/-- **`Order::is_within` is right when it says yes**: if each term of one order is covered by the
other, the one is `O` of the other. -/
theorem is_within_is_right {order bound : Finset (Monomial ι)}
    (each : ∀ term ∈ order, Covers bound term) : Within (total order) (total bound) := by
  refine ⟨#order, Nat.cast_nonneg _, ?_⟩
  have all : Large fun sizes => ∀ term ∈ order, term.eval sizes ≤ total bound sizes :=
    Large.all order fun term found => by
      obtain ⟨one, one_in, other, other_in, between⟩ := each term found
      exact ((between_max between).and (Large.at_least 2)).mono fun sizes both =>
        both.1.trans (max_le (eval_le_total one_in both.2) (eval_le_total other_in both.2))
  exact all.mono fun sizes below => by
    simpa [total, nsmul_eq_mul] using sum_le_card_nsmul order _ _ below

/-- **With one size, `Order::is_within` is right when it says no, too.** -/
theorem is_within_finds_all [Unique ι] {order bound : Finset (Monomial ι)}
    (within : Within (total order) (total bound)) : ∀ term ∈ order, Covers bound term := by
  intro term found
  by_contra uncovered
  have less : ∀ other ∈ bound, other default < term default := fun other other_in => by
    by_contra most
    refine uncovered ⟨other, other_in, other, other_in, 1, 0, by simp, fun i => ?_⟩
    rw [Unique.eq_default i]
    simpa using not_lt.1 most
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

variable [LinearOrder ι]


/-- What is multiplied is less if one of the factors is. -/
theorem mean_lt {one other most : ℝ} {part rest : ℕ} (one_pos : 0 < one) (other_pos : 0 < other)
    (one_le : one ≤ most) (other_le : other ≤ most) (some : part ≠ 0) (less : one < most) :
    one ^ part * other ^ rest < most ^ (part + rest) := by
  rw [pow_add]
  exact mul_lt_mul (pow_lt_pow_left₀ less one_pos.le some)
    (pow_le_pow_left₀ other_pos.le other_le _) (pow_pos other_pos _)
    (pow_nonneg (one_pos.le.trans one_le) _)

/-- Wherever the sizes are large enough, a term that is left is as large as any. Terms can outgrow
each other in a circle only where they are equally large, and then the last of them in any order that
goes with adding powers is left. -/
theorem reduced_has_largest (terms : Finset (Monomial ι)) :
    Large fun sizes => ∀ term ∈ terms, ∃ left ∈ reduced terms, term.eval sizes ≤ left.eval sizes := by
  classical
  have means : ∀ term ∈ terms, Large fun sizes : ι → ℝ =>
      Covers (terms.erase term) term →
        ∃ one ∈ terms.erase term, ∃ other ∈ terms.erase term, ∃ part rest : ℕ, 0 < part + rest ∧
          (part + rest) • term ≤ part • one + rest • other ∧
          term.eval sizes ^ (part + rest) ≤ one.eval sizes ^ part * other.eval sizes ^ rest := by
    intro term _
    by_cases covered : Covers (terms.erase term) term
    · obtain ⟨one, one_in, other, other_in, part, rest, some, most⟩ := covered
      exact (between_eval most).mono fun sizes below _ =>
        ⟨one, one_in, other, other_in, part, rest, some, most, below⟩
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
  obtain ⟨one, one_in, other, other_in, part, rest, some, most, below⟩ := each last last_in covered
  have pos := fun term : Monomial ι => term.eval_pos big
  have le : ∀ {of : Monomial ι}, of ∈ terms.erase last → of.eval sizes ≤ last.eval sizes :=
    fun of_in => same ▸ highest _ (mem_of_mem_erase of_in)
  have before : ∀ {of : Monomial ι}, of ∈ terms.erase last → of.eval sizes = last.eval sizes →
      toLex of < toLex last := fun of_in equal =>
    lt_of_le_of_ne (latest _ (mem_filter.2 ⟨mem_of_mem_erase of_in, equal.trans same⟩))
      fun eq => ne_of_mem_erase of_in (toLex_inj.1 eq)
  have one_before : part ≠ 0 → toLex one < toLex last := fun some => before one_in <| by
    by_contra differs
    exact below.not_gt
      (mean_lt (pos one) (pos other) (le one_in) (le other_in) some ((le one_in).lt_of_ne differs))
  have other_before : rest ≠ 0 → toLex other < toLex last := fun some => before other_in <| by
    by_contra differs
    refine below.not_gt ?_
    rw [mul_comm, add_comm]
    exact mean_lt (pos other) (pos one) (le other_in) (le one_in) some
      ((le other_in).lt_of_ne differs)
  have lex : (part + rest) • toLex last ≤ part • toLex one + rest • toLex other :=
    Pi.toLex_monotone most
  refine lex.not_gt ?_
  rw [add_nsmul]
  rcases Nat.eq_zero_or_pos part with rfl | some_part
  · have some_rest : rest ≠ 0 := by omega
    simpa using nsmul_lt_nsmul_right some_rest (other_before some_rest)
  · refine add_lt_add_of_lt_of_le (nsmul_lt_nsmul_right some_part.ne' (one_before some_part.ne')) ?_
    rcases Nat.eq_zero_or_pos rest with rfl | some_rest
    · simp
    · exact nsmul_le_nsmul_right (other_before some_rest.ne').le rest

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
