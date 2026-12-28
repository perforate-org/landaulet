module

public import Mathlib.Analysis.SpecialFunctions.Log.Base
public import Mathlib.Algebra.Order.Group.PiLex
public import Mathlib.Algebra.Order.Monoid.Prod
public import Mathlib.Order.Prod.Lex.Basic
public import Mathlib.Tactic.FieldSimp
public import Mathlib.Tactic.Linarith

/-!
# How fast a term grows

The term `n^(halves / 2) * log2(n)^logs` of one size, and products of such terms over all sizes, as
`crates/core/src/monomial.rs` has them. To multiply terms is to add their powers, and a term whose
powers are at most those of another is at most the other for sizes that are large enough.
-/

@[expose] public section

namespace Landaulet

open Finset Filter

/-- `halves` and `logs`, with more halves always the faster growth: `Power` in Rust. -/
abbrev Power := ℕ ×ₗ ℕ

/-- A product of powers of the sizes `ι`: `Monomial` in Rust, where a size that is left out has no
powers. -/
abbrev Monomial (ι : Type*) := ι → Power

namespace Power

/-- The value at one size: `Power::eval` in Rust, for sizes of at least 1. -/
noncomputable def eval (p : Power) (n : ℝ) : ℝ :=
  √n ^ (ofLex p).1 * Real.logb 2 n ^ (ofLex p).2

theorem eval_zero (n : ℝ) : eval 0 n = 1 := by simp [eval]

theorem eval_add (p q : Power) (n : ℝ) : eval (p + q) n = eval p n * eval q n := by
  simp only [eval, ofLex_add, Prod.fst_add, Prod.snd_add, pow_add]
  ring

theorem one_le_logb {n : ℝ} (large : 2 ≤ n) : 1 ≤ Real.logb 2 n := by
  rw [Real.le_logb_iff_rpow_le (by norm_num) (by linarith)]
  simpa using large

theorem eval_pos (p : Power) {n : ℝ} (large : 2 ≤ n) : 0 < eval p n := by
  have root : 0 < √n := Real.sqrt_pos.2 (by linarith)
  have log : 0 < Real.logb 2 n := lt_of_lt_of_le one_pos (one_le_logb large)
  exact mul_pos (pow_pos root _) (pow_pos log _)

/-- Any power of the logarithm is in the end at most any share of the square root. -/
theorem log_below_root (logs : ℕ) {share : ℝ} (positive : 0 < share) :
    ∀ᶠ n : ℝ in atTop, Real.logb 2 n ^ logs ≤ share * √n := by
  have small := (Real.isLittleO_pow_log_id_atTop (n := logs)).comp_tendsto Real.tendsto_sqrt_atTop
  have scale : 0 < (2 / Real.log 2) ^ logs :=
    pow_pos (div_pos two_pos (Real.log_pos one_lt_two)) _
  filter_upwards [small.def (div_pos positive scale), eventually_ge_atTop 1] with n below large
  have nonneg : 0 ≤ n := by linarith
  have log : Real.logb 2 n = 2 / Real.log 2 * Real.log √n := by
    rw [Real.logb, Real.log_sqrt nonneg]
    ring
  have root : 0 ≤ √n := Real.sqrt_nonneg n
  simp only [Function.comp, id, Real.norm_eq_abs, abs_of_nonneg root] at below
  calc Real.logb 2 n ^ logs = (2 / Real.log 2) ^ logs * Real.log √n ^ logs := by
        rw [log, mul_pow]
    _ ≤ (2 / Real.log 2) ^ logs * (share / (2 / Real.log 2) ^ logs * √n) :=
        mul_le_mul_of_nonneg_left ((le_abs_self _).trans below) scale.le
    _ = share * √n := by field_simp

/-- A power that is less grows so much slower that it is in the end below any share. -/
theorem eval_lt {p q : Power} (less : p < q) {share : ℝ} (positive : 0 < share) :
    ∀ᶠ n : ℝ in atTop, eval p n ≤ share * eval q n := by
  rcases Prod.Lex.lt_iff.1 less with halves | ⟨halves, logs⟩
  · filter_upwards [log_below_root (ofLex p).2 positive, eventually_ge_atTop 2] with n below large
    have root : 1 ≤ √n := Real.one_le_sqrt.2 (by linarith)
    have log := one_le_logb large
    have grown : √n ^ ((ofLex p).1 + 1) ≤ √n ^ (ofLex q).1 := pow_le_pow_right₀ root halves
    have one : 1 ≤ Real.logb 2 n ^ (ofLex q).2 := one_le_pow₀ log
    calc eval p n ≤ √n ^ (ofLex p).1 * (share * √n) :=
          mul_le_mul_of_nonneg_left below (by positivity)
      _ = share * (√n ^ ((ofLex p).1 + 1) * 1) := by ring
      _ ≤ share * eval q n :=
          mul_le_mul_of_nonneg_left (mul_le_mul grown one zero_le_one (by positivity)) positive.le
  · have grows := (Real.tendsto_logb_atTop one_lt_two).eventually_ge_atTop (1 / share)
    filter_upwards [grows, eventually_ge_atTop 2] with n much large
    have log := one_le_logb large
    have more : Real.logb 2 n ^ ((ofLex p).2 + 1) ≤ Real.logb 2 n ^ (ofLex q).2 :=
      pow_le_pow_right₀ log logs
    have most : 1 ≤ share * Real.logb 2 n := by
      rwa [div_le_iff₀ positive, mul_comm] at much
    have power : 0 ≤ Real.logb 2 n ^ (ofLex p).2 := by positivity
    have same : √n ^ (ofLex p).1 = √n ^ (ofLex q).1 := by rw [halves]
    calc eval p n = √n ^ (ofLex q).1 * (1 * Real.logb 2 n ^ (ofLex p).2) := by
          rw [eval, same, one_mul]
      _ ≤ √n ^ (ofLex q).1 * (share * Real.logb 2 n * Real.logb 2 n ^ (ofLex p).2) := by gcongr
      _ = √n ^ (ofLex q).1 * (share * Real.logb 2 n ^ ((ofLex p).2 + 1)) := by ring
      _ ≤ √n ^ (ofLex q).1 * (share * Real.logb 2 n ^ (ofLex q).2) := by gcongr
      _ = share * eval q n := by rw [eval]; ring

theorem eval_le {p q : Power} (most : p ≤ q) : ∀ᶠ n : ℝ in atTop, eval p n ≤ eval q n := by
  rcases most.eq_or_lt with rfl | less
  · exact Eventually.of_forall fun _ => le_rfl
  · simpa using eval_lt less one_pos

end Power

/-- What holds for all sizes that are large enough, all of them together. -/
def Large {ι : Type*} (holds : (ι → ℝ) → Prop) : Prop :=
  ∃ least : ℝ, ∀ sizes : ι → ℝ, (∀ i, least ≤ sizes i) → holds sizes

namespace Large

variable {ι : Type*} {P Q : (ι → ℝ) → Prop}

theorem mono (large : Large P) (follows : ∀ sizes, P sizes → Q sizes) : Large Q :=
  let ⟨least, all⟩ := large
  ⟨least, fun sizes above => follows sizes (all sizes above)⟩

theorem and (one : Large P) (other : Large Q) : Large fun sizes => P sizes ∧ Q sizes :=
  let ⟨a, all⟩ := one
  let ⟨b, both⟩ := other
  ⟨max a b, fun sizes above =>
    ⟨all sizes fun i => (le_max_left a b).trans (above i),
      both sizes fun i => (le_max_right a b).trans (above i)⟩⟩

theorem at_least (least : ℝ) : Large fun sizes : ι → ℝ => ∀ i, least ≤ sizes i :=
  ⟨least, fun _ above => above⟩

/-- What holds for each of finitely many things holds for all of them at once. -/
theorem all {κ : Type*} (each : Finset κ) {R : κ → (ι → ℝ) → Prop}
    (large : ∀ k ∈ each, Large (R k)) : Large fun sizes => ∀ k ∈ each, R k sizes := by
  classical
  induction each using Finset.induction_on with
  | empty => exact ⟨0, by simp⟩
  | insert k rest _ rest_large =>
    have one := large k (mem_insert_self k rest)
    have others := rest_large fun j found => large j (mem_insert_of_mem found)
    exact (one.and others).mono fun sizes both j found => by
      rcases mem_insert.1 found with rfl | found
      · exact both.1
      · exact both.2 j found

theorem of_size (i : ι) {R : ℝ → Prop} (large : ∀ᶠ n in atTop, R n) :
    Large fun sizes : ι → ℝ => R (sizes i) :=
  let ⟨least, all⟩ := eventually_atTop.1 large
  ⟨least, fun sizes above => all (sizes i) (above i)⟩

end Large

namespace Monomial

variable {ι : Type*} [Fintype ι]

/-- The value at the sizes: `Monomial::eval` in Rust. -/
noncomputable def eval (term : Monomial ι) (sizes : ι → ℝ) : ℝ :=
  ∏ i, Power.eval (term i) (sizes i)

theorem eval_zero (sizes : ι → ℝ) : eval 0 sizes = 1 := by
  simp [eval, Power.eval_zero]

/-- `Monomial::times` in Rust adds the powers, and is the product. -/
theorem eval_add (a b : Monomial ι) (sizes : ι → ℝ) :
    eval (a + b) sizes = eval a sizes * eval b sizes := by
  simp [eval, Power.eval_add, prod_mul_distrib]

theorem eval_nsmul (times : ℕ) (a : Monomial ι) (sizes : ι → ℝ) :
    eval (times • a) sizes = eval a sizes ^ times := by
  induction times with
  | zero => simp [eval_zero]
  | succ times ih => rw [succ_nsmul, eval_add, ih, pow_succ]

theorem eval_sum {κ : Type*} (each : Finset κ) (term : κ → Monomial ι) (sizes : ι → ℝ) :
    eval (∑ k ∈ each, term k) sizes = ∏ k ∈ each, eval (term k) sizes := by
  classical
  induction each using Finset.induction_on with
  | empty => simp [eval_zero]
  | insert k rest new ih => rw [sum_insert new, prod_insert new, eval_add, ih]

theorem eval_pos (term : Monomial ι) {sizes : ι → ℝ} (large : ∀ i, 2 ≤ sizes i) :
    0 < eval term sizes :=
  prod_pos fun i _ => Power.eval_pos (term i) (large i)

/-- A term with no more powers of any size is at most the other. -/
theorem eval_le {a b : Monomial ι} (most : a ≤ b) :
    Large fun sizes => eval a sizes ≤ eval b sizes := by
  have each := Large.all univ fun i _ => Large.of_size i (Power.eval_le (most i))
  exact (each.and (Large.at_least 2)).mono fun sizes both =>
    prod_le_prod₀ (fun i _ => (Power.eval_pos (a i) (both.2 i)).le) fun i found => both.1 i found

end Monomial

end Landaulet
