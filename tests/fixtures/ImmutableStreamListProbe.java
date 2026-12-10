import java.util.List;
import java.util.stream.Stream;

public final class ImmutableStreamListProbe {
    public static void main(String[] ignored) {
        List<String> stream = Stream.of("a", null, "a").toList();
        System.out.println(stream.getClass().getSimpleName() + ":" + stream);
        System.out.println(stream.contains(null) + ":" + stream.indexOf(null) + ":" + stream.lastIndexOf("a"));
        List<String> emptyStream = Stream.of(new String[0]).toList();
        System.out.println((emptyStream == Stream.of(new String[0]).toList())
                + ":" + (emptyStream == List.<String>of()) + ":" + emptyStream.contains(null));
        List<String> noNulls = Stream.of("a", "b").toList();
        List<String> copy = List.copyOf(noNulls);
        System.out.println(copy.getClass().getSimpleName() + ":" + (copy == noNulls) + ":" + copy);
        try {
            List.copyOf(stream);
        } catch (NullPointerException error) {
            System.out.println(error.getClass().getSimpleName());
        }
    }
}
