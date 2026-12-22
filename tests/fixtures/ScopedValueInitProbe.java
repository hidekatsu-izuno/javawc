public class ScopedValueInitProbe {
    public static void main(String[] args) {
        for (int attempt = 0; attempt < 3; attempt++) {
            try {
                System.out.println(ScopedValue.newInstance().hashCode());
            } catch (Throwable failure) {
                for (Throwable cause = failure; cause != null; cause = cause.getCause()) {
                    System.out.println(cause.getClass().getName() + " / " + cause.getMessage());
                }
            }
            System.setProperty("java.lang.ScopedValue.cacheSize", "16");
        }
    }
}
