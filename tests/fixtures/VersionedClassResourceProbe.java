public class VersionedClassResourceProbe extends ClassLoader {
    public static class Payload {
        public static int result() { return 73; }
    }

    private Class<?> loadPayload() throws Exception {
        String path = "META-INF/versions/26/VersionedClassResourceProbe$Payload.class";
        try (java.io.InputStream input = getResourceAsStream(path)) {
            java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
            byte[] buffer = new byte[1024];
            int count;
            while ((count = input.read(buffer)) != -1) {
                bytes.write(buffer, 0, count);
            }
            byte[] data = bytes.toByteArray();
            return defineClass("VersionedClassResourceProbe$Payload", data, 0, data.length);
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?> payload = new VersionedClassResourceProbe().loadPayload();
        System.out.println(payload.getMethod("result").invoke(null));
    }
}
