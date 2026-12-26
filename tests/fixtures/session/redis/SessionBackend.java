package probe;

import java.io.*;
import java.net.Socket;
import java.nio.charset.StandardCharsets;

// RESP2 subset for a disposable loopback Redis instance. No unjw imports.
final class SessionBackend {
    private final int port = Integer.parseInt(System.getProperty("probe.redis.port"));

    void save(String key, byte[] data, int interval) {
        if (interval > 0) command("SET", key, data, "EX", Integer.toString(interval));
        else command("SET", key, data);
    }

    byte[] load(String key) { return command("GET", key); }
    void remove(String key) { command("DEL", key); }

    private static byte[] ascii(String value) {
        return value.getBytes(StandardCharsets.US_ASCII);
    }

    private byte[] command(Object... args) {
        try (Socket socket = new Socket("127.0.0.1", port)) {
            socket.setSoTimeout(5000);
            OutputStream out = new BufferedOutputStream(socket.getOutputStream());
            out.write(ascii("*" + args.length + "\r\n"));
            for (Object arg : args) {
                byte[] data = arg instanceof byte[] ? (byte[])arg : ascii((String)arg);
                out.write(ascii("$" + data.length + "\r\n"));
                out.write(data);
                out.write(ascii("\r\n"));
            }
            out.flush();
            DataInputStream in = new DataInputStream(new BufferedInputStream(socket.getInputStream()));
            StringBuilder line = new StringBuilder();
            for (int c; (c = in.read()) != '\r';) {
                if (c < 0 || line.length() > 128) throw new IOException("invalid Redis response");
                line.append((char)c);
            }
            if (in.read() != '\n') throw new IOException("invalid Redis line ending");
            String header = line.toString();
            if ("+OK".equals(header) || ":1".equals(header) || ":0".equals(header)
                    || "$-1".equals(header)) return null;
            if (!header.startsWith("$")) throw new IOException("Redis command failed");
            int length = Integer.parseInt(header.substring(1));
            if (length < 0 || length > 1024 * 1024) throw new IOException("bad fixture length");
            byte[] result = new byte[length];
            in.readFully(result);
            if (in.read() != '\r' || in.read() != '\n') throw new IOException("truncated Redis reply");
            return result;
        } catch (IOException e) { throw new IllegalStateException(e); }
    }
}
