interface UpdatedMain {
    default void main(String[] args) { System.out.println("unexpected"); }
}
interface UpdatedBase extends OriginalBase { void main(); }
interface OriginalBase {
    default void main() { System.out.println("unexpected"); }
}
