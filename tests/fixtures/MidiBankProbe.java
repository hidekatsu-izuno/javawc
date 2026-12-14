import java.io.*;
import java.util.Arrays;
import javax.sound.midi.*;
import javax.sound.sampled.AudioInputStream;

// A self-contained SoundFont 2 bank with intentionally unsorted presets.
public class MidiBankProbe {
    static byte[] text(String s) throws IOException { return s.getBytes("US-ASCII"); }

    static byte[] chunk(String name, byte[]... parts) throws IOException {
        int n = 0;
        for (byte[] part : parts) n += part.length;
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(text(name));
        for (int i = 0; i < 4; i++) out.write(n >>> (8 * i));
        for (byte[] part : parts) out.write(part);
        if ((n & 1) != 0) out.write(0);
        return out.toByteArray();
    }

    static byte[] preset(String name, int bank, int program) throws IOException {
        byte[] p = Arrays.copyOf(text(name), 38);
        p[20] = (byte) program;
        p[22] = (byte) bank;
        return p;
    }

    static byte[] bank() throws IOException {
        byte[] pcm = new byte[100];
        pcm[2] = 33;
        pcm[3] = 12;
        byte[] sample = Arrays.copyOf(text("Tone"), 46);
        sample[20] = 1;
        sample[24] = 3;
        sample[36] = 64; // 8000 Hz
        sample[37] = 31;
        sample[40] = 60;
        sample[44] = 1;
        return chunk("RIFF", text("sfbk"),
            chunk("LIST", text("INFO"),
                chunk("ifil", new byte[]{2, 0, 4, 0}),
                chunk("INAM", text("Tiny Bank\0")),
                chunk("IENG", text("JavaWC\0\0")),
                chunk("ICMT", text("Test\0\0"))),
            chunk("LIST", text("sdta"), chunk("smpl", pcm)),
            chunk("LIST", text("pdta"),
                chunk("phdr", preset("Bells", 2, 3), preset("Kit", 128, 3),
                    preset("Keys", 0, 2), preset("EOP", 0, 0)),
                chunk("pbag", new byte[4]), chunk("pmod", new byte[10]),
                chunk("pgen", new byte[4]),
                chunk("inst", Arrays.copyOf(text("Layer"), 22), Arrays.copyOf(text("EOI"), 22)),
                chunk("ibag", new byte[4]), chunk("imod", new byte[10]),
                chunk("igen", new byte[4]), chunk("shdr", sample, Arrays.copyOf(text("EOS"), 46))));
    }

    public static void main(String[] args) throws Exception {
        Soundbank b = MidiSystem.getSoundbank(new ByteArrayInputStream(bank()));
        System.out.println(b.getName()+" "+b.getVersion()+" "+b.getVendor()+" "+b.getDescription());
        for (Instrument i : b.getInstruments()) {
            Patch p = i.getPatch();
            System.out.println(i.getName()+" "+p.getBank()+" "+p.getProgram()+" "+
                (i.getSoundbank()==b)+" "+(b.getInstrument(p)==i)+" "+i.getDataClass()+" "+i.getData());
        }
        b.getInstruments()[0] = null;
        System.out.println(b.getInstruments()[0].getName()+" "+b.getInstrument(new Patch(256,3)).getName()
            +" "+b.getInstrument(new Patch(0,3)));
        for (SoundbankResource r : b.getResources()) {
            System.out.println(r.getName()+" "+(r.getSoundbank()==b)+" "+r.getDataClass());
            if (r.getDataClass() == AudioInputStream.class) {
                try (AudioInputStream stream = (AudioInputStream) r.getData()) {
                    byte[] data = new byte[8];
                    System.out.println(stream.getFormat().getSampleRate()+" "+stream.getFrameLength()+" "+
                        stream.read(data)+" "+Arrays.toString(data));
                }
            }
        }
        File file = new File("bank.sf2");
        try (FileOutputStream out = new FileOutputStream(file)) { out.write(bank()); }
        System.out.println(MidiSystem.getSoundbank(file).getName()+" "+
            MidiSystem.getSoundbank(file.toURI().toURL()).getInstruments().length);
        ByteArrayInputStream bad = new ByteArrayInputStream(new byte[32]);
        try { MidiSystem.getSoundbank(bad); throw new AssertionError(); }
        catch (InvalidMidiDataException ex) { System.out.println(ex.getMessage()+" "+bad.available()); }
        try { MidiSystem.getSoundbank(new ByteArrayInputStream(text("RIFF"))); throw new AssertionError(); }
        catch (EOFException ex) { System.out.println("short header"); }
    }
}
