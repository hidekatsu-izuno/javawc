public final class ArchiveVerificationProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader loader = ArchiveVerificationProbe.class.getClassLoader();
        Class<?> type = Class.forName("FrameVerificationCases", false, loader);
        System.out.println("loaded " + type.getName());
        try {
            type.getConstructor();
            System.out.println("constructor available");
        } catch (VerifyError failure) {
            System.out.println("constructor " + failure.getClass().getName());
        }
        try {
            Class.forName("FrameVerificationCases", true, loader);
            System.out.println("result " + FrameVerificationCases.run());
        } catch (VerifyError failure) {
            System.out.println("initialization " + failure.getClass().getName());
        }
    }
}
