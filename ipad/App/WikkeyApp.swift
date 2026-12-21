// Wikkey, on-screen keyboard. Copyright (c) The Wikkey authors. MIT licence.
//
// The containing app: it chooses and edits boards, sets the options and
// explains how to turn the keyboard on. It has no network code.

import SwiftUI
import UIKit

@main
struct WikkeyApp: App {
    @StateObject private var library = Library()
    @Environment(\.scenePhase) private var scenePhase

    init() {
        // Titles in regular and medium weights, never the heavy defaults.
        let title = UIFont.systemFont(ofSize: 17, weight: .medium)
        UINavigationBar.appearance().titleTextAttributes = [.font: title, .foregroundColor: Palette.ink]
        UISegmentedControl.appearance().setTitleTextAttributes([.foregroundColor: Palette.ink], for: .normal)
        UISegmentedControl.appearance().setTitleTextAttributes([.foregroundColor: Palette.ink], for: .selected)
    }

    var body: some Scene {
        WindowGroup {
            HomeView()
                .environmentObject(library)
                .tint(Color.ink)
        }
        .onChange(of: scenePhase) { _, phase in
            if phase != .active { library.saveNow() }
        }
    }
}

enum Route: Hashable {
    case board(String)
    case options
    case setup
}
