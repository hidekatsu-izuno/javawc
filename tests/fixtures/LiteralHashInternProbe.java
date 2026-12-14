public class LiteralHashInternProbe {
    public static void main(String[] args) {
        System.out.println("rJ9hQ2".hashCode());
        String other = new String(new char[]{'r', 'J', '9', 'h', 'Q', '2'});
        String first = other.intern();
        System.out.println(first == other);
        System.out.println(first == "rJ9hQ2");
    }
}
