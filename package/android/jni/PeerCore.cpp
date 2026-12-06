// The JNI side of PeerCore.kt: each function passes its arguments straight to loro_iroh_core. Strings cross as UTF-8
// in byte arrays, both ways, since JNI's own string functions speak a modified UTF-8 that garbles emoji.
//
// A peer's handle owns the Rust peer and the Kotlin listener Rust calls from its own threads, which attach to the JVM
// on their first event and detach when they end.

#include <jni.h>

#include <cstdint>
#include <mutex>
#include <vector>

#include "loro_iroh_core.h"

namespace {

struct Listener {
  JavaVM *vm;
  jobject object;
  jmethodID hear;
};

struct Handle {
  LoroIrohPeer *peer;
  Listener *listener;
};

// Rust's threads live as long as the peer, so each attaches once rather than around every event, and this detaches
// it when it ends, as the JVM asks of every thread it was attached to.
struct ThreadAttachment {
  JavaVM *vm = nullptr;

  ~ThreadAttachment() {
    if (vm != nullptr) {
      vm->DetachCurrentThread();
    }
  }
};

thread_local ThreadAttachment attachment;

// Rust takes the JVM and a context once in the process's life, however many peers it opens.
std::once_flag androidInitialization;

JNIEnv *attachedEnvironment(JavaVM *vm) {
  JNIEnv *env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void **>(&env), JNI_VERSION_1_6) == JNI_OK) {
    return env;
  }
  // As a daemon, the thread doesn't keep the process from exiting.
  if (vm->AttachCurrentThreadAsDaemon(&env, nullptr) != JNI_OK) {
    return nullptr;
  }
  attachment.vm = vm;
  return env;
}

void deliver(void *context, LoroIrohEvent event) {
  auto *listener = static_cast<Listener *>(context);
  JNIEnv *env = attachedEnvironment(listener->vm);
  if (env == nullptr) {
    return;
  }
  env->CallVoidMethod(listener->object, listener->hear, static_cast<jint>(event));
  // An exception can't travel up through Rust, so it ends here, in the log.
  if (env->ExceptionCheck()) {
    env->ExceptionDescribe();
    env->ExceptionClear();
  }
}

Handle *handleOf(jlong handle) {
  return reinterpret_cast<Handle *>(handle);
}

LoroIrohPeer *peerOf(jlong handle) {
  return handleOf(handle)->peer;
}

std::vector<uint8_t> bytesOf(JNIEnv *env, jbyteArray array) {
  const jsize length = env->GetArrayLength(array);
  std::vector<uint8_t> bytes(static_cast<size_t>(length));
  env->GetByteArrayRegion(array, 0, length, reinterpret_cast<jbyte *>(bytes.data()));
  return bytes;
}

jbyteArray arrayOf(JNIEnv *env, LoroIrohString string) {
  const auto length = static_cast<jsize>(string.length);
  jbyteArray array = env->NewByteArray(length);
  if (array != nullptr && length > 0) {
    env->SetByteArrayRegion(array, 0, length, reinterpret_cast<const jbyte *>(string.data));
  }
  loro_iroh_string_free(string);
  return array;
}

} // namespace

extern "C" {

JNIEXPORT jlong JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_create(JNIEnv *env, jclass, jbyteArray room,
                                                                         jbyteArray path, jobject listener,
                                                                         jobject appContext) {
  JavaVM *vm = nullptr;
  if (env->GetJavaVM(&vm) != JNI_OK) {
    return 0;
  }
  std::call_once(androidInitialization, [env, vm, appContext] {
    loro_iroh_android_initialize(vm, env->NewGlobalRef(appContext));
  });
  jclass type = env->GetObjectClass(listener);
  jmethodID hear = env->GetMethodID(type, "hear", "(I)V");
  env->DeleteLocalRef(type);
  if (hear == nullptr) {
    return 0;
  }
  auto *context = new Listener{vm, env->NewGlobalRef(listener), hear};
  const std::vector<uint8_t> roomBytes = bytesOf(env, room);
  const std::vector<uint8_t> pathBytes = bytesOf(env, path);
  LoroIrohPeer *peer =
      loro_iroh_peer_create(roomBytes.data(), roomBytes.size(), pathBytes.data(), pathBytes.size(), deliver, context);
  if (peer == nullptr) {
    env->DeleteGlobalRef(context->object);
    delete context;
    return 0;
  }
  return reinterpret_cast<jlong>(new Handle{peer, context});
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_destroy(JNIEnv *env, jclass, jlong handle) {
  Handle *owned = handleOf(handle);
  // Rust calls the listener no more once this returns, so it can go too.
  loro_iroh_peer_destroy(owned->peer);
  env->DeleteGlobalRef(owned->listener->object);
  delete owned->listener;
  delete owned;
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_id(JNIEnv *env, jclass, jlong handle) {
  return arrayOf(env, loro_iroh_peer_id(peerOf(handle)));
}

JNIEXPORT jint JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_port(JNIEnv *, jclass, jlong handle) {
  return loro_iroh_peer_port(peerOf(handle));
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_addresses(JNIEnv *env, jclass, jlong handle) {
  return arrayOf(env, loro_iroh_peer_addresses(peerOf(handle)));
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_addRemote(JNIEnv *env, jclass, jlong handle,
                                                                              jbyteArray id, jbyteArray addresses) {
  const std::vector<uint8_t> idBytes = bytesOf(env, id);
  const std::vector<uint8_t> addressBytes = bytesOf(env, addresses);
  return loro_iroh_peer_add_remote(peerOf(handle), idBytes.data(), idBytes.size(), addressBytes.data(),
                                   addressBytes.size());
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_setOnline(JNIEnv *, jclass, jlong handle,
                                                                          jboolean isOnline) {
  loro_iroh_peer_set_online(peerOf(handle), isOnline == JNI_TRUE);
}

JNIEXPORT jlong JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_linkCount(JNIEnv *, jclass, jlong handle) {
  return static_cast<jlong>(loro_iroh_peer_link_count(peerOf(handle)));
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_networkChanged(JNIEnv *, jclass, jlong handle) {
  loro_iroh_peer_network_changed(peerOf(handle));
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_spliceText(JNIEnv *env, jclass, jlong handle,
                                                                               jbyteArray name, jlong index,
                                                                               jlong deleteCount, jbyteArray text) {
  const std::vector<uint8_t> nameBytes = bytesOf(env, name);
  const std::vector<uint8_t> textBytes = bytesOf(env, text);
  return loro_iroh_peer_splice_text(peerOf(handle), nameBytes.data(), nameBytes.size(), static_cast<size_t>(index),
                                    static_cast<size_t>(deleteCount), textBytes.data(), textBytes.size());
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_addEntry(JNIEnv *env, jclass, jlong handle,
                                                                               jbyteArray name, jbyteArray value) {
  const std::vector<uint8_t> nameBytes = bytesOf(env, name);
  const std::vector<uint8_t> valueBytes = bytesOf(env, value);
  return arrayOf(env, loro_iroh_peer_add_entry(peerOf(handle), nameBytes.data(), nameBytes.size(), valueBytes.data(),
                                               valueBytes.size()));
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_setEntry(JNIEnv *env, jclass, jlong handle,
                                                                             jbyteArray name, jbyteArray key,
                                                                             jbyteArray value) {
  const std::vector<uint8_t> nameBytes = bytesOf(env, name);
  const std::vector<uint8_t> keyBytes = bytesOf(env, key);
  const std::vector<uint8_t> valueBytes = bytesOf(env, value);
  return loro_iroh_peer_set_entry(peerOf(handle), nameBytes.data(), nameBytes.size(), keyBytes.data(),
                                  keyBytes.size(), valueBytes.data(), valueBytes.size());
}

JNIEXPORT jboolean JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_deleteEntry(JNIEnv *env, jclass, jlong handle,
                                                                                jbyteArray name, jbyteArray key) {
  const std::vector<uint8_t> nameBytes = bytesOf(env, name);
  const std::vector<uint8_t> keyBytes = bytesOf(env, key);
  return loro_iroh_peer_delete_entry(peerOf(handle), nameBytes.data(), nameBytes.size(), keyBytes.data(),
                                     keyBytes.size());
}

JNIEXPORT jbyteArray JNICALL Java_com_margelo_nitro_loroiroh_PeerCore_pull(JNIEnv *env, jclass, jlong handle) {
  return arrayOf(env, loro_iroh_peer_pull(peerOf(handle)));
}

} // extern "C"
