use crate::pnp;

struct ReplacedBranch {
    original_address: u32,
    new_branch_instruction: u32,
}

fn replace_arm_branch(
    instruction_address: u32,
    branch_instruction: u32,
    new_jump_address: u32,
) -> ReplacedBranch {
    let original_offset = (branch_instruction << 8) as i32 >> 6;
    let original_address = (instruction_address as i32 + original_offset + 8) as u32;

    if branch_instruction >> 24 != 0xeb {
        return ReplacedBranch {
            original_address: 0,
            new_branch_instruction: branch_instruction,
        };
    }

    let new_offset = (((new_jump_address as i32 - instruction_address as i32 - 8) >> 2) & 0x00FFFFFF) as u32;
    let new_branch_instruction = (branch_instruction & 0xFF000000) | new_offset;

    ReplacedBranch {
        original_address,
        new_branch_instruction,
    }
}

pub fn hook_addr(address: u32, new_jump_address: u32) -> u32 {
    let branch_instruction: u32 = pnp::read(address);
    let replaced_branch = replace_arm_branch(address, branch_instruction, new_jump_address);
    pnp::write(
        pnp::pa_from_va_ptr(address),
        &replaced_branch.new_branch_instruction,
    );
    replaced_branch.original_address
}

#[macro_export]
macro_rules! hook_game_branch {
  (game_name = $game_name:expr, $($fn_name:ident = $address:expr,)+) => {
      $(
          mod $fn_name {
              #[allow(non_upper_case_globals)]
              pub(super) static mut return_addr: u32 = 0;
          }
      )*

      let trampoline_addr = $crate::pnp::get_trampoline_addr();

      unsafe {
          $(
              $fn_name::return_addr = $crate::utils::hook_addr($address, trampoline_addr);
          )*
      }

      pub unsafe extern "C" fn route_hook(stack_pointer: *mut u32) {
          let regs = core::slice::from_raw_parts_mut(stack_pointer, 15);

          $(
              if regs[13] == ($address + 4) {
                  $fn_name(regs, stack_pointer.add(15));
                  regs[14] = regs[13];
                  regs[13] = $fn_name::return_addr;
              }
          )*

          regs.rotate_right(1);
      }

      let route_hook_addr = $crate::pnp::get_route_hook_addr();
      $crate::pnp::write($crate::pnp::pa_from_va_ptr(route_hook_addr), &(route_hook as u32));
  };
}

pub use hook_game_branch;

#[macro_export]
macro_rules! hook_game_branch_seed_regs {
    (
      game_name = $game_name:expr,
      normal = $normal_fn:ident = $normal_address:expr,
      before_update = $update_fn:ident = $update_address:expr,
      after_seed_one = $after_seed_one_fn:ident = $after_seed_one_address:expr,
      after_seed_two = $after_seed_two_fn:ident = $after_seed_two_address:expr,
      skip = $skip_fn:ident = $skip_address:expr,
  ) => {
        mod $normal_fn {
            #[allow(non_upper_case_globals)]
            pub(super) static mut return_addr: u32 = 0;
        }
        mod $update_fn {
            #[allow(non_upper_case_globals)]
            pub(super) static mut return_addr: u32 = 0;
        }
        mod $after_seed_one_fn {
            #[allow(non_upper_case_globals)]
            pub(super) static mut return_addr: u32 = 0;
        }
        mod $after_seed_two_fn {
            #[allow(non_upper_case_globals)]
            pub(super) static mut return_addr: u32 = 0;
        }
        mod $skip_fn {
            #[allow(non_upper_case_globals)]
            pub(super) static mut return_addr: u32 = 0;
        }

        let trampoline_addr = $crate::pnp::get_trampoline_addr();

        unsafe {
            $normal_fn::return_addr = $crate::utils::hook_addr($normal_address, trampoline_addr);
            $update_fn::return_addr = $crate::utils::hook_addr($update_address, trampoline_addr);
            $after_seed_one_fn::return_addr = $crate::utils::hook_addr($after_seed_one_address, trampoline_addr);
            $after_seed_two_fn::return_addr = $crate::utils::hook_addr($after_seed_two_address, trampoline_addr);
            $skip_fn::return_addr = $crate::utils::hook_addr($skip_address, trampoline_addr);
        }

        #[cfg_attr(target_os = "horizon", export_name = "pokereader_y_seed_dispatch")]
        pub unsafe extern "C" fn route_hook(stack_pointer: *mut u32) {
            let regs = core::slice::from_raw_parts_mut(stack_pointer, 15);

            if regs[13] == ($update_address + 4) {
                $update_fn();
                regs[14] = regs[13];
                regs[13] = $update_fn::return_addr;
            } else if regs[13] == ($normal_address + 4) {
                regs[14] = regs[13];
                regs[13] = $normal_fn(regs, $normal_fn::return_addr);
            } else if regs[13] == ($after_seed_one_address + 4) {
                $after_seed_one_fn(regs, stack_pointer.add(15));
                regs[14] = regs[13];
                regs[13] = $after_seed_one_fn::return_addr;
            } else if regs[13] == ($after_seed_two_address + 4) {
                $after_seed_two_fn(regs, stack_pointer.add(15));
                regs[14] = regs[13];
                regs[13] = $after_seed_two_fn::return_addr;
            } else if regs[13] == ($skip_address + 4) {
                let skip_original = $skip_fn(regs, stack_pointer.add(15));
                regs[14] = regs[13];
                if !skip_original {
                    regs[13] = $skip_fn::return_addr;
                }
            }

            regs.rotate_right(1);
        }

        #[cfg(target_os = "horizon")]
        extern "C" { fn pokereader_y_seed_hook_entry(); }
        #[cfg(target_os = "horizon")]
        let entry = pokereader_y_seed_hook_entry as u32;
        #[cfg(not(target_os = "horizon"))]
        let entry = route_hook as u32;
        let route_hook_addr = $crate::pnp::get_route_hook_addr();
        $crate::pnp::write($crate::pnp::pa_from_va_ptr(route_hook_addr), &entry);
    };
}

pub use hook_game_branch_seed_regs;

#[cfg(test)]
mod test {
    use super::*;

    mod replace_arm_branch {
        use super::*;

        #[test]
        fn branch_link_before() {
            let result = replace_arm_branch(0x1a8360, 0xeb000a86, 0x14aa9c);
            assert_eq!(result.original_address, 0x1aad80);
            assert_eq!(result.new_branch_instruction, 0xebfe89cd);
        }

        #[test]
        fn branch_link_after() {
            let result = replace_arm_branch(0x1a8360, 0xeb000a86, 0x1a93ac);
            assert_eq!(result.original_address, 0x1aad80);
            assert_eq!(result.new_branch_instruction, 0xeb000411);
        }

        #[test]
        fn ignores_non_branch_instructions() {
            let result = replace_arm_branch(0x10db0c, 0xaabbccdd, 0x1a0000);
            assert_eq!(result.original_address, 0);
            assert_eq!(result.new_branch_instruction, 0xaabbccdd);
        }
    }
}
