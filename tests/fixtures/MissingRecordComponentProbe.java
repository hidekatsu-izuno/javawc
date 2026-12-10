// Package the record classes and this entry point, omitting the External class.
package probe.records;

public class MissingRecordComponentProbe {
    static class External {}
    record Available(String value) {}
    record Unavailable(External value) {}
    record UnavailableArray(External[][] value) {}

    private static void inspect(Class<?> type) {
        System.out.println(type.isRecord());
        for (int attempt = 0; attempt < 2; attempt++) {
            try {
                System.out.println(type.getRecordComponents()[0].getType().getName());
            } catch (LinkageError error) {
                for (Throwable cause = error; cause != null; cause = cause.getCause()) {
                    System.out.println(cause.getClass().getName() + " " + cause.getMessage());
                }
            }
        }
    }

    public static void main(String[] args) {
        inspect(Available.class);
        inspect(Unavailable.class);
        inspect(UnavailableArray.class);
    }
}
