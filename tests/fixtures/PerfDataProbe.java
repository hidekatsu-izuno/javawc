package jdk.internal.perf;

import java.io.IOException;
import java.nio.ByteBuffer;

public class PerfDataProbe {
    public static int exercise() throws IOException {
        Perf perf = new Perf();
        long started = perf.highResCounter();
        ByteBuffer view = perf.attach(0);
        if (!view.isDirect() || view.capacity() != 32768 || view.get(0) != (byte) 0xca
                || view.get(1) != (byte) 0xfe || view.get(2) != (byte) 0xc0
                || view.get(3) != (byte) 0xc0 || view.get(4) != 1 || view.get(5) != 2
                || view.get(7) != 1 || view.getInt(24) != 32 || view.getInt(28) != 0) return 1;

        ByteBuffer counter = perf.createLong("java.test", 3, 1, 41);
        int entry = view.getInt(24);
        int value = entry + view.getInt(entry + 16);
        if (view.getInt(28) != 1 || view.get(entry + 12) != (byte) 'J'
                || view.get(entry + 13) != 1 || view.get(entry + 14) != 1
                || view.get(entry + 15) != 3 || view.getLong(value) != 41
                || counter.capacity() != 8 || counter.getLong(0) != 41) return 2;
        counter.putLong(0, 42);
        if (view.getLong(value) != 42 || perf.attach(1).getLong(value) != 42) return 3;
        perf.close(view);
        if (counter.getLong(0) != 42) return 4;

        ByteBuffer text = perf.createByteArray("test.測定", 3, 5, new byte[]{'a', 'b', 'c'}, 2);
        int textEntry = entry + view.getInt(entry);
        int textName = textEntry + view.getInt(textEntry + 4);
        int textValue = textEntry + view.getInt(textEntry + 16);
        if (view.get(textName + 5) != (byte) 0xe6 || view.get(textName + 6) != (byte) 0xb8
                || view.get(textName + 7) != (byte) 0xac || view.getInt(28) != 2
                || view.getInt(textEntry + 8) != 3 || view.get(textEntry + 12) != (byte) 'B'
                || text.capacity() != 3 || text.get(0) != 'a' || text.get(1) != 'b'
                || text.get(2) != 0) return 5;
        text.put(1, (byte) 'd');
        if (view.get(textValue + 1) != 'd') return 6;

        try { perf.createLong("test.測定", 3, 1, 9); return 7; }
        catch (IllegalArgumentException expected) {}
        try { perf.createLong("test.retry", 4, 1, 0); return 8; }
        catch (IllegalArgumentException expected) {}
        if (view.getInt(28) != 2 || perf.createLong("test.retry", 2, 6, -2).getLong(0) != -2) return 9;

        ByteBuffer overflow = perf.createByteArray("overflow", 3, 5, new byte[]{'a'}, 35000);
        if (overflow.capacity() != 35001 || overflow.get(0) != 'a' || overflow.get(1) != 0
                || view.getInt(28) != 3 || view.getInt(12) < 35001) return 10;
        overflow.put(35000, (byte) 7);
        if (overflow.get(35000) != 7 || counter.getLong(0) != 42) return 11;

        try { perf.attach(-1); return 12; }
        catch (IllegalArgumentException expected) {}
        try { perf.attach(2); return 13; }
        catch (IOException expected) {}
        try { perf.createByteArray("invalid", 3, 5, null, 1); return 14; }
        catch (NullPointerException expected) {}
        if (perf.highResFrequency() != 1000000000L || perf.highResCounter() < started
                || view.getLong(16) < started) return 15;
        return 42;
    }
}

final class Perf {
    static { registerNatives(); }
    private static native void registerNatives();
    private native ByteBuffer attach0(int pid) throws IOException;
    private native void detach(ByteBuffer buffer);
    public ByteBuffer attach(int pid) throws IOException { return attach0(pid); }
    public void close(ByteBuffer buffer) { detach(buffer); }
    native ByteBuffer createLong(String name, int variability, int units, long value);
    native ByteBuffer createByteArray(String name, int variability, int units, byte[] value, int size);
    native long highResCounter();
    native long highResFrequency();
}
