use guard_engine::pipe::{descriptor, CLIENT_RIGHTS};

#[test]
fn an_elevated_engine_does_not_let_the_user_pose_as_it() {
    let sddl = descriptor("S-1-5-21-1", true);
    assert!(sddl.contains("(A;;0x12019b;;;S-1-5-21-1)"), "{sddl}");
    // 0x4 is "create pipe instance"
    assert_eq!(CLIENT_RIGHTS & 0x4, 0);
}
