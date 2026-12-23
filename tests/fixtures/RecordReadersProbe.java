public class RecordReadersProbe {
    public static void main(String[] args) {
        Sample sample = new Sample();
        for (int i = 0; i < 3; i++) {
            for (int j = 0; j < 2; j++) {
                try {
                    System.out.println(switch (i) {
                        case 0 -> RecordReaders.call0(sample);
                        case 1 -> RecordReaders.call1(sample);
                        default -> RecordReaders.call2(sample);
                    });
                } catch (LinkageError e) {
                    String module = RecordReaders.class.getModule().toString();
                    System.out.println(i + " " + e.getClass().getName() + " "
                            + e.getMessage().replace(module, "<caller module>"));
                    if (e.getCause() != null) {
                        System.out.println(e.getCause().getClass().getName() + " "
                                + e.getCause().getMessage().replace(module, "<caller module>"));
                    }
                }
            }
        }
        System.out.println("finished");
    }
}
