import java.util.stream.Stream;

public class MapMultiAvailabilityProbe {
    public static void main(String[] args) {
        for (String type : new String[]{"Int", "Long", "Double"}) {
            try {
                System.out.println(Class.forName("java.util.stream." + type + "Stream$" + type + "MapMultiConsumer"));
            } catch (ClassNotFoundException e) {
                System.out.println("absent " + type);
            }
        }
        try {
            System.out.println(Stream.class.getMethod("mapMulti", java.util.function.BiConsumer.class));
        } catch (NoSuchMethodException e) {
            System.out.println("absent mapMulti");
        }
    }
}
