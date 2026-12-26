package probe;

import java.io.*;

// A separate file per key also detects leaked rows after ID rotation.
final class SessionBackend {
    private File file(String key) { return new File("/data", key); }

    void save(String key, byte[] data, int interval) throws IOException {
        try (FileOutputStream out = new FileOutputStream(file(key))) {
            out.write(data);
        }
    }

    byte[] load(String key) {
        if (!file(key).exists()) return null;
        try (FileInputStream in = new FileInputStream(file(key))) {
            return in.readAllBytes();
        } catch (IOException e) { throw new IllegalStateException(e); }
    }

    void remove(String key) {
        File row = file(key);
        if (row.exists() && !row.delete()) throw new IllegalStateException();
    }
}
