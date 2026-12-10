public class GenericRecordClassTextProbe {
    public record Box<T extends CharSequence>(T item) {}
    sealed interface Choice<T> permits OpenChoice, ClosedChoice {}
    static non-sealed class OpenChoice<T> implements Choice<T> {}
    static final class ClosedChoice implements Choice<String> {}
    static class OrdinaryChild extends OpenChoice<String> {}

    public static void main(String[] args) {
        Class<?>[] types = { Box.class, Box[].class, Choice.class, OpenChoice.class,
                ClosedChoice.class, OrdinaryChild.class };
        for (Class<?> type : types) {
            System.out.println(type.toGenericString());
        }
    }
}
