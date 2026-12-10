import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.channels.Channel;
import java.nio.channels.SocketChannel;

public final class FileChannelDispatchScopeProbe {
    private static final class DormantChannel implements Channel {
        @Override
        public boolean isOpen() {
            return true;
        }

        @Override
        public void close() throws IOException {
            SocketChannel.open().close();
        }
    }

    public static void main(String[] args) throws Exception {
        String file = "owned-channel.bin";
        try (FileOutputStream output = new FileOutputStream(file)) {
            output.write(54);
        }
        Channel unrelated = new DormantChannel();
        try (FileInputStream input = new FileInputStream(file)) {
            System.out.println("byte " + input.read() + " " + input.getChannel().position());
        }
        System.out.println("unrelated " + unrelated.isOpen());
    }
}
