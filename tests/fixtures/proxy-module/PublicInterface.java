package proxy.api;

import proxy.internal.SignatureType;

public interface PublicInterface {
    int call(SignatureType[] values);
}
