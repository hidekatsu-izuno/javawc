import java.io.IOException;
import javax.net.ssl.*;

public class SslSocketNegotiationProbe {
    static SSLParameters parameters(String version, String group, String scheme) {
        SSLParameters p = new SSLParameters();
        p.setProtocols(new String[]{version});
        // Require ECDHE in TLS 1.2 so a finite-field suite cannot bypass the group test.
        p.setCipherSuites(new String[]{version.equals("TLSv1.3") ? "TLS_AES_128_GCM_SHA256"
                : "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256"});
        p.setNamedGroups(new String[]{group});
        p.setSignatureSchemes(new String[]{scheme});
        return p;
    }

    static void handshake(SSLSocket socket, boolean server, String mode, SslConstraintsProbe.Rules rules)
            throws Exception {
        try {
            exchange(socket, server, mode);
        } catch (IOException e) {
            // A peer can close after its Finished but before application data.
            if (!mode.equals("observe-denial")) throw e;
            System.out.println("rejected");
        }
        if (mode.startsWith("shares-") && (rules.offeredXdh == 0 || rules.offeredEc == 0))
            throw new AssertionError(mode + " XDH=" + rules.offeredXdh + " EC=" + rules.offeredEc);
        if (mode.equals("expect-EC") && (rules.offeredEc != 1 || rules.offeredXdh != 0))
            throw new AssertionError("server did not select P-256");
        if (mode.equals("expect-XDH") && (rules.offeredXdh != 1 || rules.offeredEc != 0))
            throw new AssertionError("server did not select X25519");
        if (mode.startsWith("peer-") && !rules.checked) throw new AssertionError("missing peer key");
    }

    static void exchange(SSLSocket socket, boolean server, String mode) throws Exception {
        socket.setSoTimeout(15000);
        try {
            if (mode.equals("deny-io") || mode.equals("peer-deny-io")) {
                if (server) socket.getInputStream().read();
                else socket.getOutputStream().write(42);
                throw new AssertionError("implicit handshake allowed");
            }
            socket.startHandshake();
        } catch (IOException e) {
            System.out.println("rejected");
            return;
        }
        if (server) {
            if (socket.getInputStream().read() != 42) throw new IOException("missing request");
            socket.getOutputStream().write(73);
        } else {
            socket.getOutputStream().write(42);
            if (socket.getInputStream().read() != 73) throw new IOException("missing reply");
        }
        System.out.println(socket.getSession().getProtocol());
    }

    public static void main(String[] args) throws Exception {
        SSLContext context = SslCipherOrderProbe.context();
        SSLParameters p = parameters(args[1], args[2], args[3]);
        int option = args[0].equals("server") ? 4 : 5;
        String mode = args.length > option ? args[option] : "";
        SslConstraintsProbe.Rules rules = new SslConstraintsProbe.Rules();
        if (mode.startsWith("shares-") || mode.startsWith("expect-")) {
            p.setNamedGroups(new String[]{"x25519", "secp256r1"});
            rules.denied = mode.startsWith("shares-") ? mode : "shares-none";
            p.setAlgorithmConstraints(rules);
        } else if (mode.startsWith("peer-")) {
            rules.quiet = true;
            rules.denied = mode.equals("peer-allow") ? "ephemeral" : "ephemeral-deny";
            p.setAlgorithmConstraints(rules);
        } else if (mode.startsWith("deny-")) {
            if (mode.equals("deny-group")) {
                p.setNamedGroups(null);
                rules.denied = args[2];
            } else if (mode.equals("deny-scheme")) {
                p.setSignatureSchemes(null);
                rules.denied = args[3];
                rules.usage = java.security.CryptoPrimitive.SIGNATURE;
            } else {
                rules.denied = p.getCipherSuites()[0];
            }
            p.setAlgorithmConstraints(rules);
        }
        if (args[0].equals("server")) {
            try (SSLServerSocket server = (SSLServerSocket)context.getServerSocketFactory()
                    .createServerSocket(0, 1, java.net.InetAddress.getByName("127.0.0.1"))) {
                server.setSSLParameters(p);
                if (mode.equals("no-create")) server.setEnableSessionCreation(false);
                server.setSoTimeout(20000);
                System.out.println(server.getLocalPort());
                System.out.flush();
                try (SSLSocket socket = (SSLSocket)server.accept()) {
                    handshake(socket, true, mode, rules);
                }
            }
        } else {
            try (SSLSocket socket = (SSLSocket)context.getSocketFactory()
                    .createSocket("127.0.0.1", Integer.parseInt(args[4]))) {
                socket.setSSLParameters(p);
                if (mode.equals("no-create")) socket.setEnableSessionCreation(false);
                handshake(socket, false, mode, rules);
            }
        }
    }
}
